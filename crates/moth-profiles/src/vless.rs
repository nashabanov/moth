//! Convert the supported share-link subset into a self-contained engine input.
use crate::catalog::{INVALID, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use moth_core::lifecycle::Input;
use moth_xray::config;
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
    if url.scheme() != "vless" || url.password().is_some() || !url.path().is_empty() {
        return Err(INVALID);
    }
    let id = Uuid::parse_str(url.username()).map_err(|_| INVALID)?;
    let port = url.port().filter(|p| *p > 0).ok_or(INVALID)?;
    let address = match url.host().ok_or(INVALID)? {
        Host::Domain(s) => hostname(s)?,
        Host::Ipv4(s) => s.to_string(),
        Host::Ipv6(s) => s.to_string(),
    };
    let mut fields = BTreeMap::new();
    for (k, v) in url.query_pairs() {
        if v.chars().any(|c| c.is_control() || c == '\u{fffd}')
            || fields.insert(k.into_owned(), v.into_owned()).is_some()
        {
            return Err(INVALID);
        }
    }
    let security = fields.remove("security").ok_or(INVALID)?;
    let network = fields.remove("type").unwrap_or_else(|| "raw".into());
    let network = match network.as_str() {
        "tcp" | "raw" => "raw",
        "xhttp" => "xhttp",
        _ => return Err(INVALID),
    };
    if fields.remove("encryption").is_some_and(|v| v != "none") {
        return Err(INVALID);
    }
    let mut server = json!({"address":address,"port":port,"id":id,"encryption":"none"});
    let mut stream = json!({"network":network,"security":security});
    let sni = fields.remove("sni").unwrap_or_else(|| address.clone());
    let mut options = json!({"serverName":hostname(&sni)?});
    if network == "raw" && fields.remove("headerType").is_some_and(|v| v != "none") {
        return Err(INVALID);
    }
    if fields.get("flow").is_some_and(String::is_empty) {
        fields.remove("flow");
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
                if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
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
        "reality" if network == "raw" => {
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
            if let Some(flow) = fields.remove("flow") {
                if flow != "xtls-rprx-vision" {
                    return Err(INVALID);
                }
                server["flow"] = json!(flow);
            }
            stream["realitySettings"] = options;
        }
        _ => return Err(INVALID),
    }
    if network == "xhttp" {
        let host = hostname(&fields.remove("host").ok_or(INVALID)?)?;
        let path = fields.remove("path").ok_or(INVALID)?;
        let mode = fields.remove("mode").ok_or(INVALID)?;
        if !path.starts_with('/') || mode != "packet-up" {
            return Err(INVALID);
        }
        stream["xhttpSettings"] = json!({"host":host,"path":path,"mode":mode});
    }
    if !fields.is_empty() {
        return Err(INVALID);
    }
    let config = json!({"inbounds":[{"listen":"127.0.0.1","port":1080,"protocol":"socks","settings":{"auth":"noauth","udp":false}}],"outbounds":[{"protocol":"vless","settings":server,"streamSettings":stream}]});
    let bytes = serde_json::to_vec(&config).map_err(|_| INVALID)?;
    config::endpoint(&bytes).map_err(|_| INVALID)?;
    Ok(Input::new(bytes, "/".into()))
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
