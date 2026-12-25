use serde_json::Value;
use std::time::Duration;

pub type Fields = Vec<(&'static str, String)>;

#[derive(Debug)]
pub enum Error {
    Certificate,
    Message(String),
}

fn parse(data: &[u8]) -> Result<Fields, Error> {
    let bad_data =
        || Error::Message("Устройство не вернуло системные сведения в ожидаемом формате.".into());
    let json: Value = serde_json::from_slice(data).map_err(|_| bad_data())?;
    let mut fields = Vec::new();
    for (key, title) in [
        ("device", "Модель"),
        ("serial", "Серийный номер"),
        ("version", "Прошивка"),
        ("build", "Сборка"),
        ("partition", "Раздел"),
        ("commit", "Коммит"),
    ] {
        let text = match &json[key] {
            Value::String(s) if !s.is_empty() => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => continue,
        };
        fields.push((title, text));
    }
    if fields.is_empty() {
        return Err(bad_data());
    }
    if let Some(minutes) = json["run_minutes"].as_u64() {
        fields.push((
            "Наработка",
            format!("{} ч {} мин", minutes / 60, minutes % 60),
        ));
    } else if let Some(hours) = json["run_hours"].as_u64() {
        fields.push(("Наработка", format!("{hours} ч")));
    }
    if let Some(recovery) = json["recovery"].as_bool() {
        let mode = if recovery {
            "Восстановление (Recovery)"
        } else if json["safe_mode"] == true {
            "Безопасный"
        } else {
            "Обычный"
        };
        fields.push(("Режим", mode.into()));
    }
    Ok(fields)
}

pub fn request(url: &str, allow_self_signed: bool) -> Result<Fields, Error> {
    // This agent lives for one read-only request to the selected IP.
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(6)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .disable_verification(allow_self_signed)
                .build(),
        )
        .http_status_as_error(false)
        .build();
    let mut response = config
        .new_agent()
        .get(format!("{url}/backend?action=sys"))
        .call()
        .map_err(|err| match err {
            ureq::Error::Timeout(_) => Error::Message("Устройство не ответило за 6 секунд.".into()),
            _ if !allow_self_signed
                && url.starts_with("https://")
                && err.to_string().to_lowercase().contains("certificate") =>
            {
                Error::Certificate
            }
            _ => Error::Message(format!("Ошибка соединения: {err}")),
        })?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => {
            return Err(Error::Message(
                "Доступ ограничен. Откройте веб-интерфейс и войдите на устройство.".into(),
            ));
        }
        code => return Err(Error::Message(format!("Устройство вернуло HTTP {code}."))),
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(32 * 1024)
        .read_to_vec()
        .map_err(|e| Error::Message(format!("Ошибка чтения ответа: {e}")))?;
    parse(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn firmware_response() {
        let fields = parse(br#"{"device":"ODNFC-LAN-C","serial":"001234","build":42,"run_minutes":124,"run_hours":2,"safe_mode":true,"recovery":false}"#).unwrap();
        assert_eq!(
            fields.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>(),
            ["ODNFC-LAN-C", "001234", "42", "2 ч 4 мин", "Безопасный"]
        );
        assert!(parse(b"{}").is_err());
        assert!(parse(b"<html>").is_err());
    }

    fn local_request(status: u16) -> Result<Fields, Error> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
            assert_eq!(lines.next().unwrap(), "GET /backend?action=sys HTTP/1.1");
            for line in lines {
                if line.is_empty() {
                    break;
                }
            }
            let body = r#"{"device":"ODNFC-LAN","recovery":true}"#;
            write!(
                socket,
                "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let result = request(&url, false);
        server.join().unwrap();
        result
    }

    #[test]
    fn read_only_system_request() {
        assert_eq!(
            local_request(200).unwrap()[1].1,
            "Восстановление (Recovery)"
        );
        assert!(matches!(local_request(401), Err(Error::Message(m)) if m.contains("Доступ")));
        assert!(matches!(local_request(302), Err(Error::Message(m)) if m.contains("302")));
    }
}
