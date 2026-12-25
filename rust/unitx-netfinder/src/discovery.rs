mod unicast;
use mdns_sd::{DaemonEvent, Receiver, ServiceDaemon, ServiceEvent, instance_name_unescaped};
use std::net::IpAddr;

const HTTP: &str = "_http._tcp.local.";
const HTTPS: &str = "_https._tcp.local.";

#[derive(Clone, Debug)]
pub struct Address {
    pub name: String,
    pub host: String,
    pub url: String,
    service: String,
    ip: IpAddr,
}

#[derive(Default)]
pub struct Devices(pub Vec<Address>);

impl Devices {
    pub(super) fn resolved(
        &mut self,
        fullname: &str,
        host: &str,
        port: u16,
        ips: impl Iterator<Item = IpAddr>,
    ) {
        let service = fullname.to_ascii_lowercase();
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let (scheme, default_port) = if service.ends_with(&format!(".{HTTPS}")) {
            ("https", 443)
        } else if service.ends_with(&format!(".{HTTP}")) {
            ("http", 80)
        } else {
            return;
        };
        let name = instance_name_unescaped(fullname);
        // Several devices can advertise the same instance name.
        self.0.retain(|a| a.service != service || a.host != host);
        if port == 0 {
            return;
        }
        let suffix = if port == default_port {
            String::new()
        } else {
            format!(":{port}")
        };
        for ip in ips {
            if ip.is_unspecified() || ip.is_multicast() {
                continue;
            }
            let literal = match ip {
                IpAddr::V4(v4) if !v4.is_broadcast() => v4.to_string(),
                IpAddr::V6(v6) if !v6.is_unicast_link_local() => format!("[{v6}]"),
                _ => continue,
            };
            self.0.push(Address {
                name: name.clone(),
                host: host.clone(),
                url: format!("{scheme}://{literal}{suffix}"),
                service: service.clone(),
                ip,
            });
        }
        self.0
            .sort_by(|a, b| (a.ip, &a.url, &a.host).cmp(&(b.ip, &b.url, &b.host)));
    }

    fn event(&mut self, event: ServiceEvent) {
        match event {
            ServiceEvent::ServiceResolved(info) => self.resolved(
                &info.fullname,
                &info.host,
                info.port,
                info.addresses.iter().map(|ip| ip.to_ip_addr()),
            ),
            ServiceEvent::ServiceRemoved(_, name) => {
                self.0.retain(|a| !a.service.eq_ignore_ascii_case(&name));
            }
            _ => {}
        }
    }
}

pub struct Browser {
    daemon: ServiceDaemon,
    services: [Receiver<ServiceEvent>; 2],
    monitor: Receiver<DaemonEvent>,
    devices: Devices,
    unicast: unicast::Queries,
}

impl Browser {
    pub fn start(daemon: ServiceDaemon) -> mdns_sd::Result<Self> {
        let subscriptions = || {
            daemon.set_ip_check_interval(2)?;
            Ok((
                [daemon.browse(HTTP)?, daemon.browse(HTTPS)?],
                daemon.monitor()?,
            ))
        };
        let (services, monitor) = subscriptions().inspect_err(|_| {
            let _ = daemon.shutdown();
        })?;
        Ok(Self {
            daemon,
            services,
            monitor,
            devices: Devices::default(),
            unicast: unicast::Queries::default(),
        })
    }

    pub fn addresses(&self) -> Vec<&Address> {
        let mut rows: Vec<_> = self
            .devices
            .0
            .iter()
            .chain(self.unicast.addresses())
            .collect();
        rows.sort_by(|a, b| (a.ip, &a.url).cmp(&(b.ip, &b.url)));
        rows.dedup_by(|a, b| a.url == b.url);
        rows
    }

    pub fn poll(&mut self) -> Result<(), String> {
        for rx in &self.services {
            for event in rx.drain() {
                if let ServiceEvent::ServiceRemoved(_, ref name) = event {
                    self.unicast.remove(name);
                }
                self.devices.event(event);
            }
            if rx.is_disconnected() {
                return Err("Поиск остановлен. Нажмите «Обновить».".into());
            }
        }
        for event in self.monitor.try_iter() {
            match event {
                DaemonEvent::Error(error) => return Err(error.to_string()),
                DaemonEvent::IpAdd(_) | DaemonEvent::IpDel(_) => self.unicast.refresh(),
                _ => {}
            }
        }
        self.unicast.poll(&self.daemon);
        Ok(())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.daemon.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdns_sd::{IfKind, ServiceInfo};
    use std::{
        net::UdpSocket,
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn separate_hosts_updates_and_removal() {
        let mut list = Devices::default();
        let http = "ODNFC-LAN._http._tcp.local.";
        let https = "ODNFC-LAN._https._tcp.local.";
        let addr = |n| std::iter::once(IpAddr::from([192, 168, 0, n]));
        list.resolved(http, "odnfc-a.local.", 80, addr(10));
        list.resolved(http, "odnfc-b.local.", 80, addr(2));
        list.resolved(http, "ODNFC-B.local.", 8080, addr(3));
        list.resolved(https, "odnfc-b.local.", 443, addr(3));
        list.resolved(
            "Controller._http._tcp.local.",
            "controller.local.",
            80,
            addr(5),
        );
        assert_eq!(
            list.0.iter().map(|a| a.url.as_str()).collect::<Vec<_>>(),
            [
                "http://192.168.0.3:8080",
                "https://192.168.0.3",
                "http://192.168.0.5",
                "http://192.168.0.10"
            ]
        );
        list.event(ServiceEvent::ServiceRemoved(
            HTTP.into(),
            http.to_lowercase(),
        ));
        assert_eq!(list.0.len(), 2);
        assert_eq!(list.0[0].host, "odnfc-b.local");
    }

    #[test]
    fn recovery_and_ipv6() {
        let mut list = Devices::default();
        list.resolved(
            "ODNFC-LAN Recovery._http._tcp.local.",
            "odnfc-recovery.local.",
            80,
            ["169.254.1.2", "fd00::7", "fe80::2"]
                .map(|s| s.parse().unwrap())
                .into_iter(),
        );
        assert_eq!(list.0.len(), 2);
        assert_eq!(list.0[0].url, "http://169.254.1.2");
        assert_eq!(list.0[1].url, "http://[fd00::7]");
    }

    #[test]
    #[ignore = "requires multicast sockets on loopback"]
    fn loopback_dns_sd() {
        let port = UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let daemon = || {
            let d = ServiceDaemon::new_with_port(port).unwrap();
            d.disable_interface(IfKind::All).unwrap();
            d.enable_interface(IfKind::LoopbackV4).unwrap();
            d
        };
        let mut browser = Browser::start(daemon()).unwrap();
        let publisher = daemon();
        for (ty, name, host, port) in [
            (HTTP, "ODNFC-LAN Recovery", "odnfc-recovery.local.", 80),
            (HTTPS, "Controller", "controller.local.", 8443),
        ] {
            let info = ServiceInfo::new(ty, name, host, "127.0.0.1", port, None).unwrap();
            publisher.register(info).unwrap();
        }
        let mut wait_for = |expected: &[&str]| {
            let start = Instant::now();
            loop {
                browser.poll().unwrap();
                let urls: Vec<_> = browser.devices.0.iter().map(|a| a.url.as_str()).collect();
                if urls == expected {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(8),
                    "received {urls:?}"
                );
                thread::sleep(Duration::from_millis(50));
            }
        };
        wait_for(&["http://127.0.0.1", "https://127.0.0.1:8443"]);
        publisher
            .unregister("ODNFC-LAN Recovery._http._tcp.local.")
            .unwrap();
        wait_for(&["https://127.0.0.1:8443"]);
        publisher.shutdown().unwrap();
    }
}
