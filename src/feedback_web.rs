//! Loopback-only feedback actions. The browser never supplies report data.
use crate::feedback::{self, Preview};
use crate::model::HostSnapshot;
use std::fs::File;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Headers<'a> {
    pub host: &'a str,
    origin: &'a str,
    token: &'a str,
}

impl<'a> Headers<'a> {
    pub fn parse(addr: SocketAddr, lines: &'a [String]) -> Option<Self> {
        if !addr.ip().is_loopback() {
            return None;
        }
        let mut result = Self::default();
        for line in lines {
            let (key, value) = line.split_once(':')?;
            let slot = match key.to_ascii_lowercase().as_str() {
                "host" => &mut result.host,
                "origin" => &mut result.origin,
                "x-gaudi2z-feedback" => &mut result.token,
                "forwarded" | "x-forwarded-for" | "x-forwarded-host" | "transfer-encoding" => {
                    return None;
                }
                "content-length" if value.trim() != "0" => return None,
                _ => continue,
            };
            if !slot.is_empty() || value.trim().is_empty() {
                return None;
            }
            *slot = value.trim();
        }
        let host = result.host;
        (host == addr.to_string() || host == format!("localhost:{}", addr.port())).then_some(result)
    }

    pub fn authorized(&self) -> bool {
        self.token.len() == 32 && self.origin == format!("http://{}", self.host)
    }
}

struct Session {
    host: String,
    token: String,
    cards: Vec<Preview>,
    opened: Option<Instant>,
}

#[derive(Default)]
pub struct Feedback(Mutex<Vec<Session>>);

impl Feedback {
    pub fn attach(&self, html: &mut String, host: &str, snapshot: &HostSnapshot) {
        let cards: Vec<_> = snapshot
            .devices
            .iter()
            .filter_map(Preview::from_card)
            .collect();
        if cards.is_empty() {
            return;
        }
        let mut random = [0_u8; 16];
        if File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut random))
            .is_err()
        {
            return;
        }
        let token = format!("{:032x}", u128::from_ne_bytes(random));
        let Ok(mut pages) = self.0.lock() else { return };
        if pages.len() >= 32 {
            pages.remove(0);
        }
        let Some(pos) = html.rfind("</body>") else {
            return;
        };
        html.insert_str(
            pos,
            &include_str!("feedback.html").replace("__TOKEN__", &token),
        );
        pages.push(Session {
            host: host.to_owned(),
            token,
            cards,
            opened: None,
        });
    }

    pub fn action(&self, headers: Headers<'_>, action: &str) -> Option<(&'static str, String)> {
        if !headers.authorized() {
            return None;
        }
        let mut pages = self.0.lock().ok()?;
        let i = pages
            .iter()
            .position(|page| page.host == headers.host && page.token == headers.token)?;
        let page = &mut pages[i];
        if action == "claim" || action == "manual" {
            if page.opened.is_some() {
                return None;
            }
            if !feedback::claim(action == "manual").ok()? {
                return Some(("204 No Content", String::new()));
            }
            let cards: Vec<_> = page
                .cards
                .iter()
                .map(|card| {
                    format!(
                        r#"{{"index":{},"report":{}}}"#,
                        card.index,
                        card.report.json()
                    )
                })
                .collect();
            page.opened = Some(Instant::now());
            return Some(("200 OK", format!("[{}]", cards.join(","))));
        }
        let page = pages.remove(i);
        drop(pages);
        if action == "cancel" {
            return Some(("204 No Content", String::new()));
        }
        if page.opened?.elapsed() >= Duration::from_secs(120) {
            return None;
        }
        let index: u32 = action.strip_prefix("send/")?.parse().ok()?;
        let card = page.cards.into_iter().find(|c| c.index == index)?;
        let (status, message) = match card.send_once() {
            Ok(()) => ("200 OK", feedback::SENT),
            Err(msg) => ("502 Bad Gateway", msg),
        };
        Some((status, format!(r#"{{"message":"{message}"}}"#)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DeviceSnapshot;

    #[test]
    fn actions_require_loopback_and_matching_origin() {
        let local = "127.0.0.1:8085".parse().unwrap();
        let mut lines = vec![
            "Host: localhost:8085".into(),
            "Origin: http://localhost:8085".into(),
            "X-Gaudi2z-Feedback: 0123456789ABCDEF0123456789ABCDEF".into(),
        ];
        assert!(Headers::parse(local, &lines).unwrap().authorized());
        assert!(Headers::parse("0.0.0.0:8085".parse().unwrap(), &lines).is_none());
        lines[1] = "Origin: https://example.org".into();
        assert!(!Headers::parse(local, &lines).unwrap().authorized());
        lines.push("Host: localhost:8085".into());
        assert!(Headers::parse(local, &lines).is_none());
        lines[0] = "Host: example.org".into();
        lines.pop();
        assert!(Headers::parse(local, &lines).is_none());
    }

    #[test]
    fn unclaimed_or_expired_tokens_cannot_send() {
        let feedback = Feedback::default();
        let mut snapshot = HostSnapshot::default();
        let mut html = String::from("<body></body>");
        feedback.attach(&mut html, "localhost", &snapshot);
        assert!(!html.contains("feedback"));
        snapshot.devices.push(DeviceSnapshot {
            vendor_id: 0x1da3,
            device_id: 0x1020,
            card_name: "HL225".into(),
            ..Default::default()
        });
        for opened in [None, Some(Instant::now() - Duration::from_secs(121))] {
            feedback.attach(&mut html, "localhost", &snapshot);
            let token = {
                let mut sessions = feedback.0.lock().unwrap();
                sessions[0].opened = opened;
                sessions[0].token.clone()
            };
            let headers = || Headers {
                host: "localhost",
                origin: "http://localhost",
                token: &token,
            };
            assert!(feedback.action(headers(), "send/0").is_none());
            assert!(feedback.action(headers(), "cancel").is_none());
        }
    }
}
