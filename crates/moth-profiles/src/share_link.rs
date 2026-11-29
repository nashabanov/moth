//! Convert the supported share-link subset into a self-contained engine input.
use crate::catalog::{INVALID, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use moth_core::lifecycle::Input;
use moth_xray::config;
use percent_encoding::percent_decode_str;
use serde_json::json;
use std::collections::BTreeMap;
use url::{Host, Url};
use uuid::Uuid;

fn hostname(value: &str) -> Result<String> {
    if let Ok(address) = value.parse::<std::net::IpAddr>() {
        return Ok(address.to_string());
    }
    let name = value.trim_end_matches('.');
    if name.is_empty()
        || value.len() > 253
        || value.ends_with("..")
        || name.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(INVALID);
    }
    Ok(name.to_ascii_lowercase())
}

pub(crate) fn supported_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("vless") || scheme.eq_ignore_ascii_case("trojan")
}

fn transport(value: &str) -> Result<&'static str> {
    match value {
        "tcp" | "raw" => Ok("raw"),
        "ws" | "websocket" => Ok("ws"),
        "httpupgrade" => Ok("httpupgrade"),
        "grpc" => Ok("grpc"),
        "xhttp" | "splithttp" => Ok("xhttp"),
        _ => Err(INVALID),
    }
}

pub fn parse(link: &str) -> Result<Input> {
    if link.len() > 8192
        || link.chars().any(|c| c.is_control() || c.is_whitespace())
        || link.as_bytes().iter().enumerate().any(|(i, &b)| {
            b == b'%'
                && !link
                    .as_bytes()
                    .get(i + 1..i + 3)
                    .is_some_and(|s| s.iter().all(u8::is_ascii_hexdigit))
        })
    {
        return Err(INVALID);
    }
    let url = Url::parse(link).map_err(|_| INVALID)?;
    let (scheme, authority) = link.split_once("://").ok_or(INVALID)?;
    let authority = authority.split(['/', '?', '#']).next().ok_or(INVALID)?;
    let (credential, remote) = authority.split_once('@').ok_or(INVALID)?;
    if !supported_scheme(scheme)
        || credential.contains(':')
        || remote.contains('@')
        || !url.path().is_empty()
    {
        return Err(INVALID);
    }
    let port = url.port().filter(|p| *p > 0).ok_or(INVALID)?;
    let address = match url.host().ok_or(INVALID)? {
        Host::Domain(s) => hostname(s)?,
        Host::Ipv4(s) => s.to_string(),
        Host::Ipv6(s) => s.to_string(),
    };
    let mut fields = BTreeMap::new();
    for (key, value) in url.query_pairs() {
        if value.chars().any(|c| c.is_control() || c == '\u{fffd}') {
            return Err(INVALID);
        }
        let value = if key == "type" {
            transport(&value)?.to_owned()
        } else {
            value.into_owned()
        };
        if fields.insert(key.into_owned(), value).is_some() {
            return Err(INVALID);
        }
    }
    let protocol = url.scheme();
    let security = match fields.remove("security") {
        Some(security) => security,
        None if protocol == "trojan" => "tls".into(),
        None => return Err(INVALID),
    };
    let network = fields.remove("type");
    let network = network.as_deref().unwrap_or("raw");
    let mut server = match protocol {
        "vless" => {
            let id = Uuid::parse_str(url.username()).map_err(|_| INVALID)?;
            if fields.remove("encryption").is_some_and(|v| v != "none") {
                return Err(INVALID);
            }
            json!({"address":address,"port":port,"id":id,"encryption":"none"})
        }
        "trojan" => {
            let password = percent_decode_str(url.username())
                .decode_utf8()
                .map_err(|_| INVALID)?;
            if password.is_empty() || password.chars().any(char::is_control) {
                return Err(INVALID);
            }
            json!({"address":address,"port":port,"password":password})
        }
        _ => return Err(INVALID),
    };
    let mut stream = json!({"network":network,"security":security});
    let sni = fields.remove("sni").unwrap_or_else(|| address.clone());
    let mut options = json!({"serverName":hostname(&sni)?});
    if network == "raw" && fields.remove("headerType").is_some_and(|v| v != "none") {
        return Err(INVALID);
    }
    if protocol == "vless"
        && let Some(flow) = fields.remove("flow").filter(|flow| !flow.is_empty())
    {
        if network != "raw" || flow != "xtls-rprx-vision" {
            return Err(INVALID);
        }
        server["flow"] = json!(flow);
    }
    if let Some(fp) = fields.remove("fp") {
        if !matches!(
            fp.as_str(),
            "chrome" | "firefox" | "safari" | "edge" | "ios" | "android"
        ) {
            return Err(INVALID);
        }
        options["fingerprint"] = json!(fp);
    }
    match security.as_str() {
        "tls" => {
            if let Some(pin) = fields.remove("pcs") {
                if pin.split(',').any(|digest| {
                    digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                }) {
                    return Err(INVALID);
                }
                options["pinnedPeerCertSha256"] = json!(pin.to_ascii_lowercase());
            }
            if let Some(alpn) = fields.remove("alpn") {
                let values: Vec<_> = alpn.split(',').collect();
                if values.iter().any(|v| !matches!(*v, "h2" | "http/1.1")) {
                    return Err(INVALID);
                }
                options["alpn"] = json!(values);
            }
            stream["tlsSettings"] = options;
        }
        "reality" if matches!(network, "raw" | "xhttp") => {
            let key = fields.remove("pbk").ok_or(INVALID)?;
            if URL_SAFE_NO_PAD.decode(&key).map_err(|_| INVALID)?.len() != 32 {
                return Err(INVALID);
            }
            options["password"] = json!(key);
            if options.get("fingerprint").is_none() {
                options["fingerprint"] = json!("chrome");
            }
            let sid = fields.remove("sid").unwrap_or_default();
            if sid.len() > 16
                || !sid.len().is_multiple_of(2)
                || !sid.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(INVALID);
            }
            options["shortId"] = json!(sid.to_ascii_lowercase());
            if let Some(path) = fields.remove("spx") {
                if !path.starts_with('/') {
                    return Err(INVALID);
                }
                options["spiderX"] = json!(path);
            }
            stream["realitySettings"] = options;
        }
        _ => return Err(INVALID),
    }
    match network {
        "ws" | "httpupgrade" | "xhttp" => {
            let mut host = fields.remove("host").unwrap_or_default();
            let path = fields.remove("path").unwrap_or_else(|| "/".into());
            if !path.starts_with('/') || host.chars().any(char::is_whitespace) {
                return Err(INVALID);
            }
            let settings = if network == "xhttp" {
                let mode = fields.remove("mode").unwrap_or_else(|| "auto".into());
                if !matches!(
                    mode.as_str(),
                    "auto" | "packet-up" | "stream-up" | "stream-one"
                ) {
                    return Err(INVALID);
                }
                // Keep the existing canonical host spelling for previously accepted XHTTP links.
                if protocol == "vless" && security == "tls" && mode == "packet-up" {
                    host = hostname(&host).unwrap_or(host);
                }
                json!({"host":host,"path":path,"mode":mode})
            } else {
                json!({"host":host,"path":path})
            };
            stream[format!("{network}Settings")] = settings;
        }
        "grpc" => {
            let service = fields
                .remove("serviceName")
                .filter(|value| !value.is_empty())
                .ok_or(INVALID)?;
            let authority = fields.remove("authority").unwrap_or_default();
            if authority.chars().any(char::is_whitespace) {
                return Err(INVALID);
            }
            stream["grpcSettings"] = json!({"serviceName":service,"authority":authority});
        }
        _ => {}
    }
    if !fields.is_empty() {
        return Err(INVALID);
    }
    let config = json!({"inbounds":[{"listen":"127.0.0.1","port":1080,"protocol":"socks","settings":{"auth":"noauth","udp":false}}],"outbounds":[{"protocol":protocol,"settings":server,"streamSettings":stream}]});
    let bytes = serde_json::to_vec(&config).map_err(|_| INVALID)?;
    config::endpoint(&bytes).map_err(|_| INVALID)?;
    let mut input = Input::new(bytes, "/".into());
    input.source = Some(moth_core::observations::InputSource::ShareLink);
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Profile, Store};
    use serde_json::Value;

    const CREDENTIAL: &str = "01234567-89ab-4def-8123-456789abcdef";

    #[test]
    fn supported_vless_transports_reopen_as_checked_socks_inputs() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("catalog");
        let store = Store::open(path.clone()).unwrap();
        for (query, stream, flow) in [
            (
                "security=tls&type=tcp",
                json!({"network":"raw","security":"tls","tlsSettings":{"serverName":"edge.example.invalid"}}),
                Value::Null,
            ),
            (
                "security=reality&pbk=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&sid=AB&flow=xtls-rprx-vision",
                json!({"network":"raw","security":"reality","realitySettings":{"serverName":"edge.example.invalid","password":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","shortId":"ab","fingerprint":"chrome"}}),
                json!("xtls-rprx-vision"),
            ),
            (
                "security=tls&type=xhttp&mode=packet-up&host=edge.example.invalid&path=%2Ftest",
                json!({"network":"xhttp","security":"tls","tlsSettings":{"serverName":"edge.example.invalid"},"xhttpSettings":{"host":"edge.example.invalid","path":"/test","mode":"packet-up"}}),
                Value::Null,
            ),
        ] {
            let input = parse(&format!(
                "vless://{CREDENTIAL}@edge.example.invalid:443?{query}"
            ))
            .unwrap();
            let id = store
                .add(Profile::manual("Server".into(), input).unwrap())
                .unwrap();
            let input = Store::open(path.clone()).unwrap().lookup(id).unwrap();
            let expected_endpoint = "127.0.0.1:1080".parse().unwrap();
            assert!(
                config::endpoint(&input.bytes).is_ok_and(|endpoint| endpoint == expected_endpoint)
            );
            let generated: Value = serde_json::from_slice(&input.bytes).unwrap();
            assert_eq!(
                generated["inbounds"],
                json!([{"listen":"127.0.0.1","port":1080,"protocol":"socks","settings":{"auth":"noauth","udp":false}}])
            );
            assert_eq!(generated["outbounds"][0]["protocol"], "vless");
            assert_eq!(generated["outbounds"][0]["streamSettings"], stream);
            assert_eq!(generated["outbounds"][0]["settings"]["flow"], flow);
        }
    }

    #[test]
    fn share_link_fields_preserve_credentials_and_decoded_transport_values() {
        let pin = "AB".repeat(32);
        for (link, expected_settings, expected_network, expected_transport) in [
            (
                format!("trojan://p%40%3A%2F%2B+%E2%98%83@[::1]:443?type=websocket&host=Edge.Example:443&path=%2Fa%3Fq%3Da%2Bb&pcs={pin}"),
                json!({"address":"::1","port":443,"password":"p@:/++☃"}),
                "ws",
                json!({"host":"Edge.Example:443","path":"/a?q=a+b"}),
            ),
            (
                format!("vless://{CREDENTIAL}@edge.example:443?security=tls&type=httpupgrade&host=Edge.Example&path=%2Fa%252Fb"),
                json!({"address":"edge.example","port":443,"id":CREDENTIAL,"encryption":"none"}),
                "httpupgrade",
                json!({"host":"Edge.Example","path":"/a%2Fb"}),
            ),
            (
                "trojan://pass@edge.example:443?type=grpc&serviceName=fixture%2Fname&authority=Edge.Example%3A443".into(),
                json!({"address":"edge.example","port":443,"password":"pass"}),
                "grpc",
                json!({"serviceName":"fixture/name","authority":"Edge.Example:443"}),
            ),
        ] {
            let input = parse(&link).unwrap();
            let value: Value = serde_json::from_slice(&input.bytes).unwrap();
            let outbound = &value["outbounds"][0];
            assert_eq!(outbound["settings"], expected_settings);
            let stream = &outbound["streamSettings"];
            assert_eq!(stream["network"], expected_network);
            assert_eq!(stream[format!("{expected_network}Settings")], expected_transport);
            if link.contains("pcs=") {
                assert_eq!(stream["tlsSettings"]["pinnedPeerCertSha256"], pin.to_lowercase());
            }
        }
        let first = parse("trojan://pass@edge.example:443?type=tcp").unwrap();
        let second = parse("trojan://pass@EDGE.EXAMPLE:443?type=raw&security=tls").unwrap();
        assert_eq!(first.bytes, second.bytes);
        let xhttp = parse("trojan://pass@edge.example:443?type=xhttp").unwrap();
        let explicit =
            parse("trojan://pass@edge.example:443?type=splithttp&mode=auto&path=%2F").unwrap();
        assert_eq!(xhttp.bytes, explicit.bytes);
    }

    #[test]
    fn invalid_share_link_fields_fail_as_one_sanitized_error() {
        for suffix in [
            "&type=websocket",
            "&%74ype=ws",
            "&security=reality",
            "&flow=",
            "&encryption=none",
            "&extra=%7B%7D",
            "&fm=%7B%7D",
            "&path=relative",
            "&path=%FF",
            "&host=%0A",
            "&allowInsecure=1",
        ] {
            let link = format!("trojan://secret@edge.example:443?type=ws{suffix}");
            assert_eq!(parse(&link).err().unwrap().to_string(), INVALID.to_string());
        }
        for credential in ["", "pa:ss", "pass:", "%FF", "%0D", "p%ZZ", "a@b"] {
            let link = format!("trojan://{credential}@edge.example:443");
            assert_eq!(parse(&link).err().unwrap().to_string(), INVALID.to_string());
        }
    }

    #[test]
    fn duplicate_security_is_sanitized_and_leaves_existing_catalog_unchanged() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("catalog");
        let store = Store::open(path.clone()).unwrap();
        let link = format!("vless://{CREDENTIAL}@edge.example.invalid:443?security=tls");
        let valid = parse(&link).unwrap();
        let id = store
            .add(Profile::manual("Existing".into(), valid).unwrap())
            .unwrap();
        let before = std::fs::read(path.join("catalog.toml")).unwrap();

        let result = parse(&format!("{link}&security=reality"))
            .and_then(|input| Profile::manual("Rejected".into(), input))
            .and_then(|profile| store.add(profile));
        let error = result.unwrap_err().to_string();
        assert_eq!(error, "Invalid or unsupported profile input.");
        assert!(!error.contains(CREDENTIAL));
        let reopened = Store::open(path.clone()).unwrap();
        assert_eq!(
            reopened
                .read()
                .unwrap()
                .profiles
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![id]
        );
        assert_eq!(std::fs::read(path.join("catalog.toml")).unwrap(), before);
    }
}
