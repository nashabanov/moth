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
    Kcp,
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
pub const VERIFY_URL: &str = "https://connectivitycheck.gstatic.com/generate_204";
impl CheckOutcome {
    pub fn description(self) -> &'static str {
        match self {
            Self::Reachable => "HTTPS request passed",
            Self::Timeout => "HTTPS request timed out",
            Self::Connection => "Proxy connection or TLS verification failed",
            Self::Response => "Destination returned an unsuccessful response",
            Self::Setup => "Could not prepare HTTPS verification",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub observed_at_unix_ms: u64,
    pub outcome: CheckOutcome,
    pub elapsed_ms: Option<u64>,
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
}
impl Default for Observations {
    fn default() -> Self {
        Self {
            protocol: None,
            check: None,
            check_progress: Some(CheckProgress::Idle),
        }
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
