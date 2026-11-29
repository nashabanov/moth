use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Socks5,
    Http,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputSource {
    Json,
    ShareLink,
    Subscription,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboundProtocol {
    Vless,
    Trojan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Tcp,
    Raw,
    Ws,
    Httpupgrade,
    Grpc,
    Xhttp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Security {
    None,
    Tls,
    Reality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outbound {
    pub protocol: OutboundProtocol,
    pub transport: Transport,
    pub security: Security,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIdentity {
    pub source: Option<InputSource>,
    pub outbound: Option<Outbound>,
}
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckProgress {
    Idle,
    Checking,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observations {
    pub protocol: Option<Protocol>,
    pub check: Option<Check>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_progress: Option<CheckProgress>,
    pub traffic: Option<Traffic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_traffic: Option<Traffic>,
}
impl Default for Observations {
    fn default() -> Self {
        Self {
            protocol: None,
            check: None,
            check_progress: Some(CheckProgress::Idle),
            traffic: None,
            previous_traffic: None,
        }
    }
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
impl Observations {
    pub fn display_at(&self, now_unix_ms: Option<u64>) -> String {
        let protocol = match self.protocol {
            Some(Protocol::Http) => "HTTP",
            Some(Protocol::Socks5) => "SOCKS5",
            None => "Unavailable",
        };
        let check = self.display_check_at(now_unix_ms);
        let progress = self.display_check_progress();
        let traffic = self
            .traffic
            .map_or_else(|| "Unavailable".into(), |v| v.to_string());
        format!(
            "Protocol: {protocol}\nCheck: {check}\nCheck progress: {progress}\nTraffic: {traffic}"
        )
    }

    pub fn display_check_at(&self, now_unix_ms: Option<u64>) -> String {
        self.check.map_or_else(
            || "Untested".into(),
            |result| {
                let display = result.to_string();
                match now_unix_ms.and_then(|now| now.checked_sub(result.observed_at_unix_ms)) {
                    Some(age) => format!("{display} ({age} ms ago)"),
                    None => display,
                }
            },
        )
    }

    pub fn display_check_progress(&self) -> &'static str {
        match self.check_progress {
            Some(CheckProgress::Idle) => "Idle",
            Some(CheckProgress::Checking) => "Checking",
            None => "Unknown",
        }
    }

    pub(crate) fn sample(&mut self, at: u64, bytes: Option<Bytes>) {
        let discontinuity = match (self.traffic, bytes) {
            (_, None) => true,
            (Some(old), Some(now)) => old
                .bytes
                .is_none_or(|b| now.received < b.received || now.sent < b.sent),
            _ => false,
        };
        self.previous_traffic = self.traffic;
        self.traffic = Some(Traffic {
            observed_at_unix_ms: at,
            bytes,
            discontinuity,
        });
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidOrigin;
pub fn origin(raw: &str) -> Result<Url, InvalidOrigin> {
    let url = Url::parse(raw).map_err(|_| InvalidOrigin)?;
    let rest = raw.strip_prefix("https://").ok_or(InvalidOrigin)?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if raw.len() > 2048
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || authority.is_empty()
        || authority.contains(['@', '/', '\\', '?', '#'])
        || url.host().is_none()
        || url.port() == Some(0)
    {
        return Err(InvalidOrigin);
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_samples_counter_decreases_and_reappearance_mark_gaps() {
        let zero = Bytes {
            received: 0,
            sent: 0,
        };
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
            assert_eq!(origin(s), Err(InvalidOrigin));
        }
        assert!(origin("https://[::1]:8443/").is_ok());
    }
}
