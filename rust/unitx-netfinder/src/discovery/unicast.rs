//! DNS-SD one-shot queries (RFC 6762 §5.1). On some direct Ethernet
//! connections a reply reaches a temporary port but not multicast port 5353.
use super::{Address, Devices, HTTP, HTTPS};
use mdns_sd::{DaemonStatus, Receiver, ServiceDaemon};
use simple_dns::{CLASS, Name, Packet, PacketFlag, Question, TYPE, rdata::RData};
use socket2::SockRef;
use std::{
    collections::HashMap,
    io,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    time::{Duration, Instant},
};

const GROUP: (Ipv4Addr, u16) = (Ipv4Addr::new(224, 0, 0, 251), 5353);

#[derive(Default)]
pub(super) struct Queries {
    links: HashMap<(u32, Ipv4Addr), Link>,
    status: Option<Receiver<DaemonStatus>>,
    checked: Option<Instant>,
}

impl Queries {
    pub fn refresh(&mut self) {
        self.checked = None;
    }

    pub fn poll(&mut self, daemon: &ServiceDaemon) {
        let now = Instant::now();
        if self
            .checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
        {
            self.status = daemon.status().ok();
            self.checked = Some(now);
        }
        if let Some(DaemonStatus::Running(state)) =
            self.status.as_ref().and_then(|rx| rx.try_recv().ok())
        {
            self.status = None;
            let mut old = std::mem::take(&mut self.links);
            for interface in state.enabled_intfs() {
                let Some(v4) = interface.ipv4() else { continue };
                for &ip in v4.addrs() {
                    let IpAddr::V4(ip) = ip else { continue };
                    if ip.is_loopback() || ip.is_unspecified() {
                        continue;
                    }
                    let key = (interface.index(), ip);
                    if let Some(link) = old.remove(&key).or_else(|| Link::new(ip, now).ok()) {
                        self.links.insert(key, link);
                    }
                }
            }
        }
        for link in self.links.values_mut() {
            link.poll(now);
        }
    }

    pub fn addresses(&self) -> impl Iterator<Item = &Address> {
        self.links
            .values()
            .flat_map(|l| l.answers.iter().map(|(a, _)| a))
    }

    pub fn remove(&mut self, name: &str) {
        for link in self.links.values_mut() {
            link.answers
                .retain(|(a, _)| !a.service.eq_ignore_ascii_case(name));
        }
    }
}

struct Link {
    socket: UdpSocket,
    next: Instant,
    delay: Duration,
    answers: Vec<(Address, Instant)>,
}

impl Link {
    fn new(ip: Ipv4Addr, now: Instant) -> io::Result<Self> {
        let socket = UdpSocket::bind((ip, 0))?;
        SockRef::from(&socket).set_multicast_if_v4(&ip)?;
        socket.set_multicast_ttl_v4(255)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            next: now,
            delay: Duration::from_secs(1),
            answers: vec![],
        })
    }

    fn poll(&mut self, now: Instant) {
        if now >= self.next {
            for ty in [HTTP, HTTPS] {
                let mut query = Packet::new_query(0);
                query.questions.push(Question::new(
                    Name::new_unchecked(ty),
                    TYPE::PTR.into(),
                    CLASS::IN.into(),
                    false,
                ));
                let _ = self
                    .socket
                    .send_to(&query.build_bytes_vec().unwrap(), GROUP);
            }
            self.next = now + self.delay;
            self.delay = (self.delay * 2).min(Duration::from_secs(8));
        }
        self.answers.retain(|(_, expires)| *expires > now);
        let mut data = [0; 9000];
        for _ in 0..32 {
            let Ok((len, src)) = self.socket.recv_from(&mut data) else {
                break;
            };
            if src.port() != GROUP.1 {
                continue;
            }
            for (row, ttl) in decode(&data[..len], src.ip()) {
                self.answers
                    .retain(|(a, _)| a.service != row.service || a.host != row.host);
                if ttl > 0 {
                    self.answers
                        .push((row, now + Duration::from_secs(ttl.min(25) as u64)));
                }
            }
        }
    }
}

// Only take complete replies for the responding device. The regular mDNS
// browser still resolves split packets, proxy announcements and IPv6.
fn decode(data: &[u8], source: IpAddr) -> Vec<(Address, u32)> {
    let mut result = Vec::new();
    let Ok(packet) = Packet::parse(data) else {
        return result;
    };
    if !packet.has_flags(PacketFlag::RESPONSE) {
        return result;
    }
    let records = || packet.answers.iter().chain(&packet.additional_records);
    for ptr in &packet.answers {
        let RData::PTR(instance) = &ptr.rdata else {
            continue;
        };
        let ty = format!("{}.", ptr.name).to_ascii_lowercase();
        if !matches!(ty.as_str(), HTTP | HTTPS) {
            continue;
        }
        let Some((srv, target)) = records().find_map(|r| match &r.rdata {
            RData::SRV(srv) if r.name == instance.0 => Some((r, srv)),
            _ => None,
        }) else {
            continue;
        };
        let Some(addr) = records().find(|r| {
            r.name == target.target
                && matches!(&r.rdata, RData::A(a) if IpAddr::V4(a.address.into()) == source)
        }) else {
            continue;
        };
        let mut rows = Devices::default();
        rows.resolved(
            &format!("{}.", instance.0),
            &target.target.to_string(),
            target.port,
            std::iter::once(source),
        );
        let ttl = ptr.ttl.min(srv.ttl).min(addr.ttl);
        result.extend(rows.0.into_iter().map(|row| (row, ttl)));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use simple_dns::{
        ResourceRecord,
        rdata::{A, SRV},
    };

    #[test]
    fn compressed_response_without_txt_on_a_direct_link() {
        let ip = Ipv4Addr::new(169, 254, 120, 132);
        for (ty, port, url) in [
            (HTTP, 80, "http://169.254.120.132"),
            (HTTPS, 8443, "https://169.254.120.132:8443"),
        ] {
            let mut reply = Packet::new_reply(0);
            let name = format!("UnitX Control.{ty}");
            let instance = Name::new_unchecked(&name);
            let host = Name::new_unchecked("control.local");
            reply.answers.push(ResourceRecord::new(
                Name::new_unchecked(ty),
                CLASS::IN,
                4500,
                RData::PTR(instance.clone().into()),
            ));
            reply.answers.push(ResourceRecord::new(
                instance,
                CLASS::IN,
                120,
                RData::SRV(SRV {
                    priority: 0,
                    weight: 0,
                    port,
                    target: host.clone(),
                }),
            ));
            reply.additional_records.push(ResourceRecord::new(
                host,
                CLASS::IN,
                90,
                RData::A(A { address: ip.into() }),
            ));
            let bytes = reply.build_bytes_vec_compressed().unwrap();
            let rows = decode(&bytes, ip.into());
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].0.url, url);
            assert_eq!(rows[0].0.name, "UnitX Control");
            assert_eq!(rows[0].0.host, "control.local");
            assert_eq!(rows[0].1, 90);
            assert!(decode(&bytes, Ipv4Addr::LOCALHOST.into()).is_empty());
            assert!(decode(&bytes[..bytes.len() - 1], ip.into()).is_empty());
        }
    }
}
