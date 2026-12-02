mod options;
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use moth_core::{
    lifecycle::{Fault, Input},
    observations::{Outbound as VerifiedOutbound, OutboundProtocol, Protocol, Security, Transport},
};
use options::{Extra, FinalMask, Raw};
pub use options::{parse_extra, parse_final_mask};
use serde::Deserialize;
use std::net::{IpAddr, SocketAddr};

// Deserialize the accepted subset strictly, including duplicate-field checks.
// Xray validates protocol semantics against the original, unmodified bytes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Config {
    inbounds: [Inbound; 1],
    outbounds: [Outbound; 1],
    log: Option<Log>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Log {
    loglevel: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Inbound {
    #[serde(deserialize_with = "inbound_listen")]
    listen: IpAddr,
    #[serde(deserialize_with = "inbound_port")]
    port: u16,
    protocol: String,
    settings: Option<Socks>,
    tag: Option<String>,
}
const INBOUND_LISTEN: &str = "Set inbounds[0].listen to a loopback IP address.";
const INBOUND_PORT: &str = "Set inbounds[0].port to a number from 1 to 65535.";

fn inbound_listen<'de, D: serde::Deserializer<'de>>(de: D) -> Result<IpAddr, D::Error> {
    serde_json::Value::deserialize(de)?
        .as_str()
        .and_then(|s| s.parse::<IpAddr>().ok())
        .filter(IpAddr::is_loopback)
        .ok_or_else(|| serde::de::Error::custom(INBOUND_LISTEN))
}

fn inbound_port<'de, D: serde::Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
    serde_json::Value::deserialize(de)?
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .filter(|&n| n != 0)
        .ok_or_else(|| serde::de::Error::custom(INBOUND_PORT))
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Socks {
    auth: Option<String>,
    udp: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Outbound {
    protocol: String,
    settings: Servers,
    stream_settings: Option<Stream>,
    tag: Option<String>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Servers {
    Legacy(LegacyServers),
    Vless(FlatVless),
    Trojan(Trojan),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlatVless {
    address: String,
    port: u16,
    id: String,
    encryption: Option<String>,
    flow: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyServers {
    vnext: Option<[Vless; 1]>,
    servers: Option<[Trojan; 1]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vless {
    address: String,
    port: u16,
    users: [User; 1],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct User {
    id: String,
    encryption: Option<String>,
    flow: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trojan {
    address: String,
    port: u16,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stream {
    network: Option<String>,
    security: Option<String>,
    tls_settings: Option<Tls>,
    reality_settings: Option<Reality>,
    xhttp_settings: Option<Xhttp>,
    ws_settings: Option<HttpTransport>,
    httpupgrade_settings: Option<HttpTransport>,
    grpc_settings: Option<Grpc>,
    kcp_settings: Option<Kcp>,
    finalmask: Option<FinalMask>,
    #[serde(alias = "tcpSettings")]
    raw_settings: Option<Raw>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Tls {
    verify_peer_cert_by_name: Option<String>,
    ech_config_list: Option<String>,
    pinned_peer_cert_sha256: Option<String>,
    server_name: Option<String>,
    fingerprint: Option<String>,
    alpn: Option<Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Reality {
    server_name: String,
    fingerprint: Option<String>,
    public_key: Option<String>,
    password: Option<String>,
    short_id: Option<String>,
    spider_x: Option<String>,
    mldsa65_verify: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Xhttp {
    #[serde(flatten)]
    inline: Extra,
    extra: Option<Extra>,
    host: String,
    path: String,
    mode: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HttpTransport {
    host: Option<String>,
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Grpc {
    #[serde(rename = "multiMode")]
    _multi_mode: Option<bool>,
    #[serde(default, rename = "serviceName")]
    _service_name: String,
    authority: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kcp {
    mtu: Option<u32>,
    tti: Option<u32>,
}

impl Xhttp {
    fn valid(&self, allow_split: bool) -> bool {
        valid_host_header(&self.host)
            && self.path.starts_with('/')
            && matches!(
                self.mode.as_str(),
                "auto" | "packet-up" | "stream-up" | "stream-one"
            )
            && match &self.extra {
                Some(extra) => {
                    self.inline.empty() && extra.valid(allow_split && self.mode != "stream-one")
                }
                None => self.inline.valid(allow_split && self.mode != "stream-one"),
            }
    }
}

pub fn valid_ech(value: &str) -> bool {
    STANDARD
        .decode(value)
        .is_ok_and(|b| b.len() > 6 && usize::from(u16::from_be_bytes([b[0], b[1]])) == b.len() - 2)
}
pub fn valid_pqv(value: &str) -> bool {
    URL_SAFE_NO_PAD.decode(value).is_ok_and(|b| b.len() == 1952)
}
impl Tls {
    fn valid(&self) -> bool {
        self.ech_config_list.as_deref().is_none_or(valid_ech)
            && self.verify_peer_cert_by_name.as_deref().is_none_or(|s| {
                s.split(',').all(|v| {
                    !v.is_empty()
                        && !v.eq_ignore_ascii_case("fromMitm")
                        && v.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".:-".contains(&b))
                })
            })
    }
}
impl Reality {
    fn valid(&self) -> bool {
        self.mldsa65_verify.as_deref().is_none_or(valid_pqv)
    }
}
pub fn valid_vless_encryption(value: &str) -> bool {
    if value == "none" {
        return true;
    }
    let mut parts = value.split('.');
    if parts.next() != Some("mlkem768x25519plus")
        || !matches!(parts.next(), Some("native" | "xorpub" | "random"))
        || !matches!(parts.next(), Some("0rtt" | "1rtt"))
    {
        return false;
    }
    let mut keys = 0;
    let mut total = 0u32;
    for (i, part) in parts.enumerate() {
        if part.len() >= 20 {
            if !URL_SAFE_NO_PAD
                .decode(part)
                .is_ok_and(|v| matches!(v.len(), 32 | 1184))
            {
                return false;
            }
            keys += 1;
        } else {
            let mut values = part.split('-').map(str::parse::<u32>);
            let (Some(Ok(chance)), Some(Ok(lo)), Some(Ok(hi)), None) =
                (values.next(), values.next(), values.next(), values.next())
            else {
                return false;
            };
            if keys > 0 || chance > 100 || lo > hi || (i == 0 && (chance != 100 || lo < 35)) {
                return false;
            }
            if i % 2 == 0 {
                total = total.saturating_add(hi);
            }
        }
    }
    keys > 0 && total <= 65553
}

impl Stream {
    fn supported(&self, flow: Option<&str>) -> bool {
        let security = self.security.as_deref();
        let network = self.network.as_deref().unwrap_or("raw");
        if (network != "xhttp" && self.xhttp_settings.is_some())
            || (network != "ws" && self.ws_settings.is_some())
            || (network != "httpupgrade" && self.httpupgrade_settings.is_some())
            || (network != "kcp" && self.kcp_settings.is_some())
            || (network != "grpc" && self.grpc_settings.is_some())
        {
            return false;
        }
        if self.tls_settings.as_ref().is_some_and(|v| !v.valid())
            || self.reality_settings.as_ref().is_some_and(|v| !v.valid())
            || self.finalmask.as_ref().is_some_and(|v| !v.valid(network))
            || self
                .raw_settings
                .as_ref()
                .is_some_and(|v| !matches!(network, "raw" | "tcp") || !v.valid())
        {
            return false;
        }
        if (self.tls_settings.is_some() && security != Some("tls"))
            || (self.reality_settings.is_some() && security != Some("reality"))
            || (security == Some("reality") && self.reality_settings.is_none())
        {
            return false;
        }
        if matches!(network, "raw" | "tcp") {
            return matches!(security, None | Some("none" | "tls" | "reality"));
        }
        if flow.is_some_and(|flow| !flow.is_empty()) {
            return false;
        }
        match network {
            "kcp" => {
                matches!(security, Some("none" | "tls"))
                    && self.kcp_settings.as_ref().is_none_or(|k| {
                        k.mtu.is_none_or(|v| (21..=65507).contains(&v))
                            && k.tti.is_none_or(|v| (10..=1000).contains(&v))
                    })
            }
            "xhttp" => {
                matches!(security, Some("none" | "tls" | "reality"))
                    && self
                        .xhttp_settings
                        .as_ref()
                        .is_some_and(|settings| settings.valid(true))
            }
            "ws" => {
                matches!(security, Some("none" | "tls"))
                    && valid_http_options(self.ws_settings.as_ref())
                    && self
                        .ws_settings
                        .as_ref()
                        .and_then(|s| s.path.as_deref())
                        .is_none_or(|p| websocket_early_data(p).is_ok())
            }
            "httpupgrade" => {
                matches!(security, Some("none" | "tls"))
                    && valid_http_options(self.httpupgrade_settings.as_ref())
            }
            "grpc" => {
                matches!(security, Some("none" | "tls" | "reality"))
                    && self.grpc_settings.as_ref().is_some_and(|settings| {
                        settings.authority.as_deref().is_none_or(valid_host_header)
                    })
            }
            _ => false,
        }
    }
}

/// Xray consumes ed from the query inside the WebSocket path.
pub fn websocket_early_data(path: &str) -> Result<Option<u32>, &'static str> {
    let path = path.split('#').next().unwrap_or(path);
    let Some((_, query)) = path.split_once('?') else {
        return Ok(None);
    };
    let mut result = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == "ed" {
            if result.is_some() {
                return Err("ed: early-data length appears more than once.");
            }
            result = Some(
                value
                    .parse()
                    .map_err(|_| "ed: expected a nonnegative integer.")?,
            );
        }
    }
    Ok(result)
}

fn valid_http_options(settings: Option<&HttpTransport>) -> bool {
    settings.is_some_and(|settings| {
        settings.host.as_deref().is_none_or(valid_host_header)
            && settings
                .path
                .as_deref()
                .is_none_or(|path| path.starts_with('/'))
    })
}

fn valid_host_header(host: &str) -> bool {
    !host
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProxyEndpoint {
    pub protocol: Protocol,
    pub address: SocketAddr,
    pub outbound: VerifiedOutbound,
}
pub fn endpoint(bytes: &[u8]) -> Result<SocketAddr, Fault> {
    Ok(proxy_endpoint(bytes)?.address)
}

/// Build the isolated listener copy without mutating the accepted input.
pub fn temporary_input(mut input: Input) -> Result<Input, Fault> {
    let address = endpoint(&input.bytes)?;
    let socket =
        std::net::TcpListener::bind((address.ip(), 0)).map_err(|_| Fault::EndpointConflict)?;
    let port = socket
        .local_addr()
        .map_err(|_| Fault::EndpointConflict)?
        .port();
    let mut document: serde_json::Value =
        serde_json::from_slice(&input.bytes).map_err(|_| Fault::InvalidConfig)?;
    document["inbounds"][0]["port"] = serde_json::Value::from(port);
    let bytes = serde_json::to_vec(&document).map_err(|_| Fault::InvalidConfig)?;
    if bytes.len() > moth_core::INPUT_LIMIT {
        return Err(Fault::InvalidConfig);
    }
    input.bytes = bytes.into();
    Ok(input)
}
/// Safe context for the referenced JSON; parser messages can contain user input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigError {
    line: Option<std::num::NonZeroUsize>,
    column: Option<std::num::NonZeroUsize>,
    help: &'static str,
}

impl ConfigError {
    fn rule(help: &'static str) -> Self {
        Self {
            line: None,
            column: None,
            help,
        }
    }

    fn decode(error: serde_json::Error) -> Self {
        // The parser exposes broad categories and positions. Match only known
        // reasons and never pass its message (which may contain input) to users.
        let message = error.to_string();
        let reason = message
            .rsplit_once(" at line ")
            .map_or(message.as_str(), |(reason, _)| reason);
        let help = match reason {
            INBOUND_LISTEN => INBOUND_LISTEN,
            INBOUND_PORT => INBOUND_PORT,
            "expected `:`" => "Insert a colon between the JSON field name and its value.",
            "expected `,` or `]`" => {
                "Separate array elements with a comma or close the array with ]."
            }
            "expected `,` or `}`" => {
                "Separate object members with a comma or close the object with }."
            }
            "key must be a string" => "Enclose the JSON field name in double quotes.",
            "trailing comma" => "Remove the trailing comma before the closing bracket or brace.",
            _ if error.is_eof() => {
                "JSON syntax is incomplete. Complete the value or close the open object or array."
            }
            _ if error.is_syntax() => {
                "Invalid JSON syntax. Check the value, separators and delimiters at this position."
            }
            _ => {
                "Unsupported Xray JSON structure. Check the field names and types against the supported configuration."
            }
        };
        Self {
            line: std::num::NonZeroUsize::new(error.line()),
            column: std::num::NonZeroUsize::new(error.column()),
            help,
        }
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(line) = self.line {
            write!(f, "Referenced JSON line {line}")?;
            if let Some(column) = self.column {
                write!(f, ", column {column}")?;
            }
            f.write_str(". ")?;
        }
        f.write_str(self.help)
    }
}

pub fn validate(bytes: &[u8]) -> Result<(), ConfigError> {
    parse_endpoint(bytes).map(|_| ())
}

pub(crate) fn proxy_endpoint(bytes: &[u8]) -> Result<ProxyEndpoint, Fault> {
    parse_endpoint(bytes).map_err(|_| Fault::InvalidConfig)
}

fn parse_endpoint(bytes: &[u8]) -> Result<ProxyEndpoint, ConfigError> {
    let Config {
        inbounds: [inbound],
        outbounds: [outbound],
        ..
    } = serde_json::from_slice(bytes).map_err(ConfigError::decode)?;
    let socks = inbound.settings.unwrap_or_default();
    let protocol = match inbound.protocol.as_str() {
        "socks" if socks.udp.unwrap_or(false) => {
            return Err(ConfigError::rule(
                "Set inbounds[0].settings.udp to false or omit it for SOCKS.",
            ));
        }
        "socks" if socks.auth.as_deref().is_some_and(|v| v != "noauth") => {
            return Err(ConfigError::rule(
                "Set inbounds[0].settings.auth to noauth or omit it for SOCKS.",
            ));
        }
        "socks" => Protocol::Socks5,
        "http" if socks.udp.is_some() || socks.auth.is_some() => {
            return Err(ConfigError::rule(
                "Omit auth and udp from inbounds[0].settings for HTTP.",
            ));
        }
        "http" => Protocol::Http,
        _ => {
            return Err(ConfigError::rule(
                "Set inbounds[0].protocol to socks or http.",
            ));
        }
    };
    let (address, port, flow) = match (outbound.protocol.as_str(), outbound.settings) {
        (
            "vless",
            Servers::Legacy(LegacyServers {
                vnext: Some([s]),
                servers: None,
            }),
        ) if !s.users[0].id.is_empty()
            && s.users[0]
                .encryption
                .as_deref()
                .is_none_or(valid_vless_encryption) =>
        {
            let [user] = s.users;
            (s.address, s.port, user.flow)
        }
        (
            "trojan",
            Servers::Legacy(LegacyServers {
                servers: Some([s]),
                vnext: None,
            }),
        )
        | ("trojan", Servers::Trojan(s))
            if !s.password.is_empty() =>
        {
            (s.address, s.port, None)
        }
        ("vless", Servers::Vless(s))
            if !s.id.is_empty() && s.encryption.as_deref().is_none_or(valid_vless_encryption) =>
        {
            (s.address, s.port, s.flow)
        }
        _ => {
            return Err(ConfigError::rule(
                "Check outbounds[0].protocol and settings against the supported VLESS and Trojan settings.",
            ));
        }
    };
    if outbound
        .stream_settings
        .as_ref()
        .is_some_and(|stream| !stream.supported(flow.as_deref()))
    {
        return Err(ConfigError::rule(
            "Check outbounds[0].streamSettings against the supported transport, security and flow combinations.",
        ));
    }
    if port == 0
        || address.is_empty()
        || !address
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".:-".contains(&c))
    {
        return Err(ConfigError::rule(
            "Use a server address and a port from 1 to 65535 in outbounds[0].settings.",
        ));
    }
    let stream = outbound.stream_settings.as_ref();
    let outbound = VerifiedOutbound {
        protocol: if outbound.protocol == "trojan" {
            OutboundProtocol::Trojan
        } else {
            OutboundProtocol::Vless
        },
        transport: match stream.and_then(|s| s.network.as_deref()) {
            Some("ws") => Transport::Ws,
            Some("httpupgrade") => Transport::Httpupgrade,
            Some("grpc") => Transport::Grpc,
            Some("kcp") => Transport::Kcp,
            Some("xhttp") => Transport::Xhttp,
            Some("raw") => Transport::Raw,
            _ => Transport::Tcp,
        },
        security: match stream.and_then(|s| s.security.as_deref()) {
            Some("tls") => Security::Tls,
            Some("reality") => Security::Reality,
            _ => Security::None,
        },
    };
    Ok(ProxyEndpoint {
        protocol,
        outbound,
        address: SocketAddr::new(inbound.listen, inbound.port),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn accepts_supported_inbound_and_outbound_combinations() {
        let vless = json!({
            "protocol": "vless",
            "settings": {
                "address": "example.invalid", "port": 443,
                "id": "01234567-89ab-4def-8123-456789abcdef", "encryption": "none"
            },
            "streamSettings": {"network": "raw", "security": "none"}
        });
        let trojan = json!({
            "protocol": "trojan",
            "settings": {"address": "example.invalid", "port": 443, "password": "fixture-secret"},
            "streamSettings": {"network": "raw", "security": "tls"}
        });
        let mut reality = vless.clone();
        reality["streamSettings"] = json!({
            "network": "raw", "security": "reality",
            "realitySettings": {
                "serverName": "example.invalid", "fingerprint": "chrome",
                "password": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "shortId": "1234"
            }
        });
        let mut vision = reality.clone();
        vision["settings"]["flow"] = json!("xtls-rprx-vision");
        let mut xhttp = vless.clone();
        xhttp["streamSettings"] = json!({
            "network": "xhttp", "security": "tls",
            "tlsSettings": {"serverName": "example.invalid"},
            "xhttpSettings": {"host": "example.invalid", "path": "/fixture", "mode": "packet-up"}
        });

        for (inbound, address, protocol) in [
            ("socks", "127.0.0.1:1080", Protocol::Socks5),
            ("http", "[::1]:1080", Protocol::Http),
        ] {
            let address: SocketAddr = address.parse().unwrap();
            for (name, outbound) in [
                ("raw VLESS", &vless),
                ("raw Trojan", &trojan),
                ("REALITY", &reality),
                ("Vision", &vision),
                ("XHTTP/TLS packet-up", &xhttp),
            ] {
                let config = json!({
                    "inbounds": [{"protocol": inbound, "listen": address.ip(), "port": address.port()}],
                    "outbounds": [outbound]
                });
                let bytes = serde_json::to_vec(&config).unwrap();
                assert_eq!(endpoint(&bytes), Ok(address), "{name} with {inbound}");
                let parsed = proxy_endpoint(&bytes).unwrap();
                assert_eq!(parsed.address, address, "{name} with {inbound}");
                assert_eq!(parsed.protocol, protocol, "{name} with {inbound}");
            }
        }

        xhttp["settings"]["flow"] = json!("xtls-rprx-vision");
        let invalid = json!({
            "inbounds": [{"protocol": "socks", "listen": "127.0.0.1", "port": 1080}],
            "outbounds": [xhttp]
        });
        assert_eq!(
            endpoint(&serde_json::to_vec(&invalid).unwrap()),
            Err(Fault::InvalidConfig)
        );
    }

    #[test]
    fn validates_new_transport_settings_on_the_selected_network() {
        for (network, security, field, options) in [
            (
                "ws",
                "tls",
                "wsSettings",
                json!({"host":"edge.example","path":"/test"}),
            ),
            (
                "httpupgrade",
                "tls",
                "httpupgradeSettings",
                json!({"host":"edge.example","path":"/test"}),
            ),
            (
                "grpc",
                "tls",
                "grpcSettings",
                json!({"authority":"edge.example","serviceName":"test"}),
            ),
            (
                "xhttp",
                "reality",
                "xhttpSettings",
                json!({"host":"edge.example","path":"/test","mode":"stream-one"}),
            ),
        ] {
            let mut config = json!({
                "inbounds":[{"listen":"127.0.0.1","port":1080,"protocol":"socks"}],
                "outbounds":[{
                    "protocol":"trojan",
                    "settings":{"address":"edge.example","port":443,"password":"test"},
                    "streamSettings":{"network":network,"security":security}
                }]
            });
            let stream = &mut config["outbounds"][0]["streamSettings"];
            stream[field] = options;
            if security == "reality" {
                stream["realitySettings"] = json!({"serverName":"edge.example","password":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"});
            }
            assert!(
                endpoint(&serde_json::to_vec(&config).unwrap()).is_ok(),
                "{network}"
            );
            let parsed = proxy_endpoint(&serde_json::to_vec(&config).unwrap()).unwrap();
            let identity = serde_json::to_value(parsed.outbound).unwrap();
            assert_eq!(identity["transport"], network);
            assert_eq!(identity["protocol"], "trojan");
            assert_eq!(identity["security"], security);
            config["outbounds"][0]["streamSettings"]["network"] = json!("raw");
            assert_eq!(
                endpoint(&serde_json::to_vec(&config).unwrap()),
                Err(Fault::InvalidConfig)
            );
        }
    }

    #[test]
    fn flat_server_settings_match_the_outbound_protocol() {
        let mut config = json!({"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],"outbounds":[{"protocol":"vless","settings":{"address":"example.invalid","port":443,"id":"test","encryption":"none"}}]});
        assert!(endpoint(&serde_json::to_vec(&config).unwrap()).is_ok());
        config["outbounds"][0]["protocol"] = json!("trojan");
        assert!(endpoint(&serde_json::to_vec(&config).unwrap()).is_err());
        config["outbounds"][0]["settings"] =
            json!({"address":"example.invalid","port":443,"password":"test"});
        assert!(endpoint(&serde_json::to_vec(&config).unwrap()).is_ok());
    }
    #[test]
    fn accepts_only_explicit_local_socks_and_self_contained_clients() {
        let mut cfg = json!({"inbounds":[{"listen":"127.0.0.1","port":1080,"protocol":"socks","settings":{"auth":"noauth"}}],"outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":"example.invalid","port":443,"users":[{"id":"fixture-secret","encryption":"none"}]}]}}]});
        assert!(endpoint(&serde_json::to_vec(&cfg).unwrap()).is_ok());
        cfg["outbounds"][0]["streamSettings"] = json!({"security":"tls","tlsSettings":{"certificates":[{"certificateFile":"key.pem"}]}});
        assert_eq!(
            endpoint(&serde_json::to_vec(&cfg).unwrap()),
            Err(Fault::InvalidConfig)
        );
        cfg["outbounds"][0] = json!({"protocol":"trojan","settings":{"servers":[{"address":"example.invalid","port":443,"password":"fixture-secret"}]}});
        assert!(endpoint(&serde_json::to_vec(&cfg).unwrap()).is_ok());
        cfg["inbounds"][0]["listen"] = json!("0.0.0.0");
        assert_eq!(
            endpoint(&serde_json::to_vec(&cfg).unwrap()),
            Err(Fault::InvalidConfig)
        );
    }
}
pub mod tunnel;
