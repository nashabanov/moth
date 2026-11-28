//! Measurements belong to one engine generation. Legacy status omits these fields.
use crate::{
    config::{Protocol, ProxyEndpoint},
    ipc::Error,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant, SystemTime};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckOutcome {
    Reachable,
    Timeout,
    Connection,
    Response,
    Setup,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub observed_at_unix_ms: u64,
    pub outcome: CheckOutcome,
    pub elapsed_ms: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bytes {
    pub received: u64,
    pub sent: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traffic {
    pub observed_at_unix_ms: u64,
    pub bytes: Option<Bytes>,
    pub discontinuity: bool,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observations {
    pub protocol: Option<Protocol>,
    pub check: Option<Check>,
    pub traffic: Option<Traffic>,
}
impl std::fmt::Display for Check {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} at {}", self.outcome, self.observed_at_unix_ms)?;
        if let Some(ms) = self.elapsed_ms {
            write!(f, " ({ms} ms elapsed)")?;
        }
        Ok(())
    }
}
impl std::fmt::Display for Traffic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.bytes {
            Some(b) => write!(f, "RX {} B   TX {} B", b.received, b.sent)?,
            None => f.write_str("Unavailable")?,
        }
        write!(f, " at {}", self.observed_at_unix_ms)?;
        if self.discontinuity {
            f.write_str(" (discontinuity)")?;
        }
        Ok(())
    }
}
impl std::fmt::Display for Observations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let protocol = match self.protocol {
            Some(Protocol::Http) => "HTTP",
            Some(Protocol::Socks5) => "SOCKS5",
            None => "Unavailable",
        };
        let check = self
            .check
            .map_or_else(|| "Untested".into(), |v| v.to_string());
        let traffic = self
            .traffic
            .map_or_else(|| "Unavailable".into(), |v| v.to_string());
        write!(
            f,
            "Protocol: {protocol}\nCheck: {check}\nTraffic: {traffic}"
        )
    }
}
impl Observations {
    pub(crate) fn sample(&mut self, at: u64, bytes: Option<Bytes>) {
        let discontinuity = match (self.traffic, bytes) {
            (_, None) => true,
            (Some(old), Some(now)) => old
                .bytes
                .is_none_or(|b| now.received < b.received || now.sent < b.sent),
            _ => false,
        };
        self.traffic = Some(Traffic {
            observed_at_unix_ms: at,
            bytes,
            discontinuity,
        });
    }
}
pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn origin(raw: &str) -> Result<Url, Error> {
    let url = Url::parse(raw).map_err(|_| Error::InvalidOrigin)?;
    let rest = raw.strip_prefix("https://").ok_or(Error::InvalidOrigin)?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if raw.len() > 2048
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || authority.is_empty()
        || authority.contains(['@', '/', '\\', '?', '#'])
        || url.host().is_none()
        || url.port() == Some(0)
    {
        return Err(Error::InvalidOrigin);
    }
    Ok(url)
}
pub(crate) fn http_client(endpoint: ProxyEndpoint) -> Option<reqwest::Client> {
    let scheme = match endpoint.protocol {
        Protocol::Http => "http",
        Protocol::Socks5 => "socks5h",
    };
    let proxy = reqwest::Proxy::all(format!("{scheme}://{}", endpoint.address)).ok()?;
    reqwest::Client::builder()
        .no_proxy()
        .proxy(proxy)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(10))
        .pool_max_idle_per_host(0)
        .build()
        .ok()
}
pub(crate) async fn check(client: Option<reqwest::Client>, origin: Url) -> Check {
    let start = Instant::now();
    let outcome = match client {
        None => CheckOutcome::Setup,
        Some(c) => match tokio::time::timeout(Duration::from_secs(10), c.head(origin).send()).await
        {
            Ok(Ok(r)) if r.status().is_success() => CheckOutcome::Reachable,
            Ok(Ok(_)) => CheckOutcome::Response,
            Ok(Err(e)) if e.is_timeout() => CheckOutcome::Timeout,
            Err(_) => CheckOutcome::Timeout,
            Ok(Err(_)) => CheckOutcome::Connection,
        },
    };
    Check {
        outcome,
        observed_at_unix_ms: now(),
        elapsed_ms: (outcome == CheckOutcome::Reachable)
            .then(|| start.elapsed().as_millis() as u64),
    }
}

pub(crate) fn parse_sample(output: &[u8], pid: u32) -> Option<Bytes> {
    let mut lines = std::str::from_utf8(output).ok()?.lines();
    let header: Vec<_> = lines.next()?.split(',').collect();
    let rx = header.iter().position(|v| *v == "bytes_in")?;
    let tx = header.iter().position(|v| *v == "bytes_out")?;
    let fields: Vec<_> = lines.next()?.split(',').collect();
    if lines.next().is_some() || fields.first()?.rsplit_once('.')?.1.parse::<u32>().ok()? != pid {
        return None;
    }
    Some(Bytes {
        received: fields.get(rx)?.parse().ok()?,
        sent: fields.get(tx)?.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_samples_counter_decreases_and_reappearance_mark_gaps() {
        let zero = parse_sample(b",bytes_out,bytes_in,\nxray.42,0,0,\n", 42).unwrap();
        assert_eq!(
            zero,
            Bytes {
                received: 0,
                sent: 0
            }
        );
        assert!(parse_sample(b",bytes_in,bytes_out,\nxray.43,0,0,\n", 42).is_none());
        let mut observations = Observations::default();
        for (i, (bytes, gap)) in [
            (Some(zero), false),
            (
                Some(Bytes {
                    received: 25,
                    sent: 40,
                }),
                false,
            ),
            (Some(zero), true),
            (None, true),
            (Some(zero), true),
        ]
        .into_iter()
        .enumerate()
        {
            observations.sample(i as u64, bytes);
            let last = observations.traffic.unwrap();
            assert_eq!((last.bytes, last.discontinuity), (bytes, gap));
        }
    }
    #[test]
    fn origin_accepts_only_an_https_authority() {
        for s in [
            "http://localhost",
            "https://a:b@localhost",
            "https://@localhost",
            "https://localhost/?secret",
            "https://localhost/a/..",
            "https://localhost//",
            "https://localhost/#secret",
        ] {
            assert_eq!(origin(s), Err(Error::InvalidOrigin));
        }
        assert!(origin("https://[::1]:8443/").is_ok());
    }
}
