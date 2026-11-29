use moth_core::{
    INPUT_LIMIT,
    lifecycle::{Fault, Input},
    observations::{
        InputSource, Outbound as VerifiedOutbound, OutboundProtocol, Protocol, Security, Transport,
    },
};
use serde::Deserialize;
use std::{
    fs::OpenOptions,
    io::Read,
    net::{IpAddr, SocketAddr},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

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
    listen: IpAddr,
    port: u16,
    protocol: String,
    settings: Option<Socks>,
    tag: Option<String>,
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
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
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
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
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
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(
    dead_code,
    reason = "Accepted JSON fields are validated by deserialization and passed verbatim to Xray."
)]
struct Tls {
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Xhttp {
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
    service_name: String,
    authority: Option<String>,
}

impl Stream {
    fn supported(&self, flow: Option<&str>) -> bool {
        let security = self.security.as_deref();
        let network = self.network.as_deref().unwrap_or("raw");
        if (network != "xhttp" && self.xhttp_settings.is_some())
            || (network != "ws" && self.ws_settings.is_some())
            || (network != "httpupgrade" && self.httpupgrade_settings.is_some())
            || (network != "grpc" && self.grpc_settings.is_some())
        {
            return false;
        }
        if matches!(network, "raw" | "tcp") {
            return matches!(security, None | Some("none" | "tls" | "reality"));
        }
        if flow.is_some_and(|flow| !flow.is_empty()) {
            return false;
        }
        if (self.tls_settings.is_some() && security != Some("tls"))
            || (self.reality_settings.is_some() && security != Some("reality"))
            || (security == Some("reality") && self.reality_settings.is_none())
        {
            return false;
        }
        match network {
            "xhttp" => {
                matches!(security, Some("tls" | "reality"))
                    && self.xhttp_settings.as_ref().is_some_and(|settings| {
                        valid_host_header(&settings.host)
                            && settings.path.starts_with('/')
                            && matches!(
                                settings.mode.as_str(),
                                "auto" | "packet-up" | "stream-up" | "stream-one"
                            )
                    })
            }
            "ws" => security == Some("tls") && valid_http_options(self.ws_settings.as_ref()),
            "httpupgrade" => {
                security == Some("tls") && valid_http_options(self.httpupgrade_settings.as_ref())
            }
            "grpc" => {
                security == Some("tls")
                    && self.grpc_settings.as_ref().is_some_and(|settings| {
                        !settings.service_name.is_empty()
                            && settings.authority.as_deref().is_none_or(valid_host_header)
                    })
            }
            _ => false,
        }
    }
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

pub fn direct_target(bytes: &[u8]) -> Result<(String, u16), Fault> {
    Ok(validated_endpoints(bytes)?.1)
}

pub(crate) fn proxy_endpoint(bytes: &[u8]) -> Result<ProxyEndpoint, Fault> {
    Ok(validated_endpoints(bytes)?.0)
}

fn validated_endpoints(bytes: &[u8]) -> Result<(ProxyEndpoint, (String, u16)), Fault> {
    let Config {
        inbounds: [inbound],
        outbounds: [outbound],
        ..
    } = serde_json::from_slice(bytes).map_err(|_| Fault::InvalidConfig)?;
    let socks = inbound.settings.unwrap_or_default();
    if !inbound.listen.is_loopback() || inbound.port == 0 {
        return Err(Fault::InvalidConfig);
    }
    let protocol = match inbound.protocol.as_str() {
        "socks"
            if !socks.udp.unwrap_or(false)
                && socks.auth.as_deref().is_none_or(|v| v == "noauth") =>
        {
            Protocol::Socks5
        }
        "http" if socks.udp.is_none() && socks.auth.is_none() => Protocol::Http,
        _ => return Err(Fault::InvalidConfig),
    };
    let (address, port, flow) = match (outbound.protocol.as_str(), outbound.settings) {
        (
            "vless",
            Servers::Legacy(LegacyServers {
                vnext: Some([s]),
                servers: None,
            }),
        ) if !s.users[0].id.is_empty() => {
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
        ("vless", Servers::Vless(s)) if !s.id.is_empty() => (s.address, s.port, s.flow),
        _ => return Err(Fault::InvalidConfig),
    };
    if outbound
        .stream_settings
        .as_ref()
        .is_some_and(|stream| !stream.supported(flow.as_deref()))
    {
        return Err(Fault::InvalidConfig);
    }
    if port == 0
        || address.is_empty()
        || !address
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".:-".contains(&c))
    {
        return Err(Fault::InvalidConfig);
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
    Ok((
        ProxyEndpoint {
            protocol,
            outbound,
            address: SocketAddr::new(inbound.listen, inbound.port),
        },
        (address, port),
    ))
}

pub fn read_input(path: &Path) -> Result<Input, Fault> {
    const LIMIT: u64 = INPUT_LIMIT as u64;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| Fault::InvalidConfig)?;
    let meta = file.metadata().map_err(|_| Fault::InvalidConfig)?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(Fault::InvalidConfig);
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::InvalidConfig)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Fault::InvalidConfig);
    }
    let absolute = std::path::absolute(path).map_err(|_| Fault::InvalidConfig)?;
    let directory = absolute
        .parent()
        .ok_or(Fault::InvalidConfig)?
        .canonicalize()
        .map_err(|_| Fault::InvalidConfig)?;
    let mut input = Input::new(bytes, directory);
    input.source = Some(InputSource::Json);
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn direct_target_comes_from_the_outbound_server() {
        let config = json!({
            "inbounds": [{"protocol": "socks", "listen": "127.0.0.1", "port": 1080}],
            "outbounds": [{
                "protocol": "vless",
                "settings": {"address": "::1", "port": 4242, "id": "fixture"}
            }]
        });
        let bytes = serde_json::to_vec(&config).unwrap();
        assert_eq!(direct_target(&bytes), Ok(("::1".into(), 4242)));
    }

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
