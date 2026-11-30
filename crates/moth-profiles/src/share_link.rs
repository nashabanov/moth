//! Convert the supported share-link subset into a self-contained engine input.
use crate::catalog;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use moth_core::lifecycle::Input;
use moth_xray::config;
use percent_encoding::percent_decode_str;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use url::{Host, Url};
use uuid::Uuid;

fn hostname(value: &str) -> Option<String> {
    if let Ok(address) = value.parse::<std::net::IpAddr>() {
        return Some(address.to_string());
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
        return None;
    }
    Some(name.to_ascii_lowercase())
}

pub(crate) fn supported_scheme(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("vless") || scheme.eq_ignore_ascii_case("trojan")
}

fn transport(value: &str) -> Result<&'static str, String> {
    match value {
        "tcp" | "raw" => Ok("raw"),
        "ws" | "websocket" => Ok("ws"),
        "httpupgrade" => Ok("httpupgrade"),
        "grpc" | "gun" => Ok("grpc"),
        "kcp" | "mkcp" => Ok("kcp"),
        "xhttp" | "splithttp" => Ok("xhttp"),
        _ => Err("type: expected raw, ws, httpupgrade, grpc, kcp or xhttp.".into()),
    }
}

pub fn parse(link: &str) -> catalog::Result<Input> {
    parse_link(link).map_err(|reason| catalog::Error::ShareLink { line: None, reason })
}

// Only recognized parameter names may be included in diagnostics.
const PARAMETERS: &[&str] = &[
    "vcn",
    "pqv",
    "ech",
    "ed",
    "eh",
    "mtu",
    "tti",
    "seed",
    "insecure",
    "type",
    "security",
    "encryption",
    "sni",
    "headerType",
    "flow",
    "fp",
    "pcs",
    "alpn",
    "pbk",
    "sid",
    "spx",
    "host",
    "path",
    "mode",
    "serviceName",
    "authority",
    "allowInsecure",
    "extra",
    "fm",
];

fn invalid_encoding(text: &str) -> bool {
    text.as_bytes().iter().enumerate().any(|(i, &b)| {
        b == b'%'
            && !text
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|s| s.iter().all(u8::is_ascii_hexdigit))
    })
}

type Fields = BTreeMap<&'static str, String>;

fn raw_header(fields: &mut Fields, stream: &mut serde_json::Value, issues: &mut Vec<String>) {
    match fields.remove("headerType").as_deref() {
        Some("http") => {
            let mut request = json!({});
            if let Some(host) = fields.remove("host") {
                if host
                    .split(',')
                    .any(|h| h.is_empty() || h.chars().any(char::is_whitespace))
                {
                    issues.push(
                        "host: expected comma-separated HTTP hosts without whitespace.".into(),
                    );
                }
                request["headers"] = json!({"Host":host.split(',').collect::<Vec<_>>()});
            }
            if let Some(path) = fields.remove("path") {
                if path.split(',').any(|p| !p.starts_with('/')) {
                    issues.push("path: each raw HTTP path must start with /.".into());
                }
                request["path"] = json!(path.split(',').collect::<Vec<_>>());
            }
            stream["rawSettings"] = json!({"header":{"type":"http","request":request}});
        }
        None | Some("none") => {}
        _ => {
            issues.push("headerType: expected none or http for raw TCP.".into());
            // The header type determines whether host and path are applicable.
            fields.remove("host");
            fields.remove("path");
        }
    }
}

fn websocket_path(
    fields: &mut Fields,
    path: &mut String,
    length_unknown: bool,
    issues: &mut Vec<String>,
) {
    let ed = fields.remove("ed");
    let eh = fields.remove("eh");
    let embedded = config::websocket_early_data(path);
    if let Err(reason) = embedded {
        issues.push(reason.into());
    }
    if ed.is_some() && matches!(embedded, Ok(Some(_))) {
        issues.push("ed: early-data length appears more than once. Keep one length.".into());
    }
    if eh.as_deref().is_some_and(|v| {
        !v.eq_ignore_ascii_case("Sec-WebSocket-Protocol")
            || (!length_unknown && ed.is_none() && matches!(embedded, Ok(None)))
    }) {
        issues.push("eh: early data requires a length and Sec-WebSocket-Protocol.".into());
    }
    if let Some(n) = ed {
        if path.contains('#') {
            issues.push("path: omit the fragment when specifying a separate ed length.".into());
        }
        if n.parse::<u32>().is_err() {
            issues.push("ed: expected a nonnegative integer.".into());
        }
        path.push(if path.contains('?') { '&' } else { '?' });
        path.push_str("ed=");
        path.push_str(&n);
    }
}

fn kcp_settings(fields: &mut Fields, issues: &mut Vec<String>) -> serde_json::Value {
    if fields.remove("headerType").is_some_and(|v| v != "none") {
        issues.push("headerType: use none for KCP.".into());
    }
    if fields.remove("seed").is_some() {
        issues.push("seed: omit the unsupported legacy KCP seed.".into());
    }
    let mut settings = json!({});
    for (name, min, max) in [("mtu", 21, 65507), ("tti", 10, 1000)] {
        if let Some(value) = fields.remove(name) {
            match value.parse::<u32>() {
                Ok(n) if (min..=max).contains(&n) => settings[name] = json!(n),
                _ => issues.push(format!("{name}: expected an integer from {min} to {max}.")),
            }
        }
    }
    settings
}

pub(super) fn parse_link(link: &str) -> Result<Input, String> {
    if link.len() > 8192 {
        return Err("url: maximum length is 8192 bytes.".into());
    }
    let (scheme, rest) = link
        .split_once("://")
        .ok_or("scheme: expected vless:// or trojan://.")?;
    if !supported_scheme(scheme) {
        return Err("scheme: expected vless:// or trojan://.".into());
    }
    let (before_fragment, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (location, query) = before_fragment
        .split_once('?')
        .unwrap_or((before_fragment, ""));
    let (credential, remote) = location
        .split_once('@')
        .ok_or("credentials: expected a credential followed by @ and a server address.")?;
    let unsafe_text =
        |v: &str| v.chars().any(|c| c.is_control() || c.is_whitespace()) || invalid_encoding(v);
    if unsafe_text(credential) || credential.contains(':') || remote.contains('@') {
        return Err(
            "credentials: percent-encode reserved characters and use valid percent escapes.".into(),
        );
    }
    if unsafe_text(remote) || remote.contains('/') {
        return Err("server: use a host and explicit port without a path.".into());
    }
    if unsafe_text(fragment) {
        return Err("fragment: percent-encode spaces and use valid percent escapes.".into());
    }
    let url = Url::parse(link).map_err(|e| match e {
        url::ParseError::InvalidPort => "port: expected a number from 1 to 65535.",
        _ => "server: expected a valid hostname or IP address.",
    })?;
    let port = url
        .port()
        .filter(|p| *p > 0)
        .ok_or("port: specify a port from 1 to 65535.")?;
    let address = match url
        .host()
        .ok_or("server: a hostname or IP address is required.")?
    {
        Host::Domain(s) => hostname(s).ok_or("server: expected a valid hostname or IP address.")?,
        Host::Ipv4(s) => s.to_string(),
        Host::Ipv6(s) => s.to_string(),
    };
    let mut fields = BTreeMap::new();
    let mut invalid = BTreeSet::new();
    let mut issues = Vec::new();
    let mut reported_unknown = false;
    for (index, raw) in query.split('&').filter(|pair| !pair.is_empty()).enumerate() {
        let (key, value) = url::form_urlencoded::parse(raw.as_bytes())
            .next()
            .expect("nonempty query pair");
        let Some(&key) = PARAMETERS.iter().find(|&&name| name == key) else {
            if !reported_unknown {
                issues.push(format!(
                    "Query parameter #{} has an unsupported name. Check the share-link compatibility table.",
                    index + 1
                ));
                reported_unknown = true;
            }
            continue;
        };
        if invalid.contains(key) {
            continue;
        }
        if fields.remove(key).is_some() {
            invalid.insert(key);
            issues.push(format!(
                "{key}: parameter appears more than once. Keep one value."
            ));
            continue;
        }
        if unsafe_text(raw) || value.chars().any(|c| c.is_control() || c == '\u{fffd}') {
            invalid.insert(key);
            issues.push(format!(
                "{key}: use valid percent-encoded UTF-8 and omit control characters."
            ));
            continue;
        }
        let value = if key == "type" {
            match transport(&value) {
                Ok(network) => network.to_owned(),
                Err(reason) => {
                    issues.push(reason);
                    invalid.insert(key);
                    continue;
                }
            }
        } else {
            value.into_owned()
        };
        fields.insert(key, value);
    }
    if invalid.contains("type") {
        return Err(issues.join("\n"));
    }
    let protocol = url.scheme();
    let network = fields.remove("type");
    let network = network.as_deref().unwrap_or("raw");
    let security = fields.remove("security");
    let security =
        security
            .as_deref()
            .unwrap_or(if protocol == "trojan" && !invalid.contains("security") {
                "tls"
            } else {
                ""
            });
    let mut server = match protocol {
        "vless" => {
            let credential = percent_decode_str(url.username())
                .decode_utf8()
                .map_err(|_| "credentials: expected a UTF-8 VLESS ID.")?;
            let id = match Uuid::parse_str(&credential) {
                Ok(id) => id.to_string(),
                Err(_)
                    if (1..=30).contains(&credential.len())
                        && !credential.chars().any(char::is_control) =>
                {
                    credential.into_owned()
                }
                Err(_) => {
                    return Err(
                        "credentials: use a UUID or a custom ID of 1 to 30 UTF-8 bytes.".into(),
                    );
                }
            };
            let encryption = fields.remove("encryption").unwrap_or_else(|| "none".into());
            if !config::valid_vless_encryption(&encryption) {
                issues.push(
                    "encryption: expected none or a valid VLESS client encryption string.".into(),
                );
            }
            json!({"address":address,"port":port,"id":id,"encryption":encryption})
        }
        "trojan" => {
            let password = percent_decode_str(url.username())
                .decode_utf8()
                .map_err(|_| "credentials: Trojan requires a valid UTF-8 password.")?;
            if password.is_empty() || password.chars().any(char::is_control) {
                return Err(
                    "credentials: Trojan requires a nonempty password without control characters."
                        .into(),
                );
            }
            json!({"address":address,"port":port,"password":password})
        }
        _ => return Err("scheme: expected vless:// or trojan://.".into()),
    };
    let supports_reality = matches!(network, "raw" | "grpc" | "xhttp");
    let security_resolved =
        matches!(security, "none" | "tls") || (security == "reality" && supports_reality);
    let mut stream = json!({"network":network,"security":security});
    if security == "none" {
        for key in ["sni", "fp"] {
            if fields.contains_key(key) {
                issues.push(format!(
                    "{key}: omit this parameter for plaintext or choose TLS."
                ));
            }
        }
    }
    let sni = fields.remove("sni").unwrap_or_else(|| address.clone());
    let mut options = json!({});
    if let Some(name) = hostname(&sni) {
        options["serverName"] = json!(name);
    } else if security_resolved && security != "none" {
        issues.push("sni: expected a valid hostname or IP address.".into());
    }
    if network == "raw" && invalid.contains("headerType") {
        fields.remove("host");
        fields.remove("path");
    } else if network == "raw" {
        raw_header(&mut fields, &mut stream, &mut issues);
    }
    if protocol == "vless"
        && let Some(flow) = fields.remove("flow").filter(|flow| !flow.is_empty())
    {
        if network != "raw"
            || security == "none"
            || !matches!(
                flow.as_str(),
                "xtls-rprx-vision" | "xtls-rprx-vision-udp443"
            )
        {
            issues.push(
                "flow: use xtls-rprx-vision or xtls-rprx-vision-udp443 with raw TLS or REALITY, or omit flow.".into(),
            );
        }
        server["flow"] = json!(flow);
    }
    if let Some(fp) = fields.remove("fp") {
        if security_resolved
            && security != "none"
            && !(security == "tls" && fp == "unsafe")
            && !matches!(
                fp.as_str(),
                "chrome"
                    | "firefox"
                    | "safari"
                    | "edge"
                    | "ios"
                    | "android"
                    | "qq"
                    | "360"
                    | "random"
                    | "randomized"
                    | "randomizednoalpn"
            )
        {
            issues
                .push("fp: expected a supported TLS fingerprint such as chrome or firefox.".into());
        }
        options["fingerprint"] = json!(fp);
    }
    match security {
        "tls" => {
            if let Some(name) = fields.remove("vcn").filter(|value| !value.is_empty()) {
                if name
                    .split(',')
                    .any(|v| hostname(v).is_none() || v.eq_ignore_ascii_case("fromMitm"))
                {
                    issues.push("vcn: use a comma-separated list of certificate names.".into());
                }
                options["verifyPeerCertByName"] = json!(name);
            }
            if let Some(ech) = fields.remove("ech").filter(|value| !value.is_empty()) {
                if !config::valid_ech(&ech) {
                    issues.push("ech: expected an inline base64 ECHConfigList.".into());
                }
                options["echConfigList"] = json!(ech);
            }
            if let Some(pin) = fields.remove("pcs").filter(|value| !value.is_empty()) {
                if pin.split(',').any(|digest| {
                    digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())
                }) {
                    issues.push("pcs: each SHA-256 pin must contain 64 hexadecimal digits.".into());
                }
                options["pinnedPeerCertSha256"] = json!(pin.to_ascii_lowercase());
            }
            if let Some(alpn) = fields.remove("alpn") {
                let values: Vec<_> = alpn.split(',').collect();
                if values.iter().any(|v| {
                    v.is_empty()
                        || v.eq_ignore_ascii_case("fromMitm")
                        || v.len() > 255
                        || !v.bytes().all(|b| b.is_ascii_graphic())
                }) {
                    issues.push(
                        "alpn: expected a comma-separated list of nonempty protocol IDs.".into(),
                    );
                }
                options["alpn"] = json!(values);
            }
            stream["tlsSettings"] = options;
        }
        "none" => {}
        "reality" if supports_reality => {
            if let Some(key) = fields.remove("pbk") {
                if !URL_SAFE_NO_PAD
                    .decode(&key)
                    .is_ok_and(|bytes| bytes.len() == 32)
                {
                    issues.push("pbk: expected a 32-byte base64url key without padding.".into());
                }
                options["password"] = json!(key);
            } else if !invalid.contains("pbk") {
                issues.push("pbk: REALITY requires a public key.".into());
            }
            if let Some(pqv) = fields.remove("pqv").filter(|value| !value.is_empty()) {
                if !config::valid_pqv(&pqv) {
                    issues.push("pqv: expected a base64url ML-DSA-65 verification key.".into());
                }
                options["mldsa65Verify"] = json!(pqv);
            }
            if options.get("fingerprint").is_none() {
                options["fingerprint"] = json!("chrome");
            }
            let sid = fields.remove("sid").unwrap_or_default();
            if sid.len() > 16
                || !sid.len().is_multiple_of(2)
                || !sid.bytes().all(|b| b.is_ascii_hexdigit())
            {
                issues.push("sid: expected an even number of hexadecimal digits, up to 16.".into());
            }
            options["shortId"] = json!(sid.to_ascii_lowercase());
            if let Some(path) = fields.remove("spx").filter(|value| !value.is_empty()) {
                if !path.starts_with('/') {
                    issues.push("spx: expected a path starting with /.".into());
                }
                options["spiderX"] = json!(path);
            }
            stream["realitySettings"] = options;
        }
        "reality" => {
            issues.push("security: REALITY requires raw TCP, gRPC or XHTTP in Moth.".into());
        }
        _ if invalid.contains("security") => {}
        _ if network == "grpc" => issues.push(
            "security: use none, tls or reality for gRPC (plaintext, TLS or REALITY).".into(),
        ),
        _ if supports_reality => issues.push("security: specify none, tls or reality.".into()),
        _ => issues.push(format!("security: specify none or tls for {network}.")),
    }
    match network {
        "ws" | "httpupgrade" | "xhttp" => {
            let mut host = fields.remove("host").unwrap_or_default();
            let mut path = fields.remove("path").unwrap_or_else(|| "/".into());
            if !path.starts_with('/') {
                issues.push("path: expected a path starting with /.".into());
            }
            if host.chars().any(char::is_whitespace) {
                issues.push("host: omit whitespace from the transport host.".into());
            }
            if network == "ws" {
                websocket_path(
                    &mut fields,
                    &mut path,
                    invalid.contains("ed") || invalid.contains("path"),
                    &mut issues,
                );
            }
            let settings = if network == "xhttp" {
                let mode = fields.remove("mode").unwrap_or_else(|| "auto".into());
                let supported = matches!(
                    mode.as_str(),
                    "auto" | "packet-up" | "stream-up" | "stream-one"
                );
                if !supported {
                    issues.push(
                        "mode: expected auto, packet-up, stream-up or stream-one for XHTTP.".into(),
                    );
                }
                // Keep the existing canonical host spelling for previously accepted XHTTP links.
                if protocol == "vless" && security == "tls" && mode == "packet-up" {
                    host = hostname(&host).unwrap_or(host);
                }
                let mut settings = json!({"host":host,"path":path,"mode":mode});
                if let Some(extra) = fields.remove("extra")
                    && supported
                    && !invalid.contains("mode")
                {
                    match config::parse_extra(&extra, mode != "stream-one") {
                        Some(value) => settings["extra"] = value,
                        None => issues
                            .push("extra: invalid or unsupported inline XHTTP settings.".into()),
                    }
                }
                settings
            } else {
                json!({"host":host,"path":path})
            };
            stream[format!("{network}Settings")] = settings;
        }
        "kcp" => stream["kcpSettings"] = kcp_settings(&mut fields, &mut issues),
        "grpc" => {
            let service = fields.remove("serviceName").unwrap_or_default();
            let authority = fields.remove("authority").unwrap_or_default();
            if authority.chars().any(char::is_whitespace) {
                issues.push("authority: omit whitespace from the gRPC authority.".into());
            }
            stream["grpcSettings"] = json!({"serviceName":service,"authority":authority});
            if let Some(mode) = fields.remove("mode") {
                if !matches!(mode.as_str(), "gun" | "multi") {
                    issues.push("mode: expected gun or multi for gRPC.".into());
                }
                stream["grpcSettings"]["multiMode"] = json!(mode == "multi");
            }
        }
        _ => {}
    }
    if let Some(fm) = fields.remove("fm") {
        match config::parse_final_mask(&fm, network) {
            Some(mask) => stream["finalmask"] = mask,
            None => issues
                .push("fm: unsupported mask or invalid inline settings for this transport.".into()),
        }
    }
    for key in fields.keys() {
        // Until security is resolved, TLS and REALITY options cannot be classified.
        if !security_resolved
            && matches!(
                *key,
                "vcn" | "ech" | "pcs" | "alpn" | "pbk" | "pqv" | "sid" | "spx"
            )
        {
            continue;
        }
        issues.push(format!(
            "{key}: unsupported for the selected settings. Remove this parameter."
        ));
    }
    if !issues.is_empty() {
        return Err(issues.join("\n"));
    }
    let config = json!({"inbounds":[{"listen":"127.0.0.1","port":1080,"protocol":"socks","settings":{"auth":"noauth","udp":false}}],"outbounds":[{"protocol":protocol,"settings":server,"streamSettings":stream}]});
    let bytes = serde_json::to_vec(&config)
        .map_err(|_| "Could not serialize the generated Xray profile.")?;
    config::endpoint(&bytes)
        .map_err(|_| "The generated profile exceeds the supported Xray configuration limits.")?;
    let mut input = Input::new(bytes, "/".into());
    input.source = Some(moth_core::observations::InputSource::ShareLink);
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Store;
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
            let doc = format!(
                "[profiles.Server]\nurl='vless://{CREDENTIAL}@edge.example.invalid:443?{query}'"
            );
            store.save(&store.named().unwrap(), &doc).unwrap();
            let input = Store::open(path.clone())
                .unwrap()
                .named()
                .unwrap()
                .resolve("Server")
                .unwrap();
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
    fn invalid_share_link_fields_produce_sanitized_diagnostics() {
        for (suffix, diagnostic) in [
            ("&type=websocket", "type: parameter appears more than once"),
            ("&%74ype=ws", "type: parameter appears more than once"),
            ("&security=reality", "security: REALITY requires"),
            ("&flow=", "flow: unsupported"),
            ("&encryption=none", "encryption: unsupported"),
            ("&extra=%7B%7D", "extra: unsupported"),
            ("&fm=%7B%7D", "fm: unsupported"),
            ("&path=relative", "path: expected a path"),
            ("&path=%FF", "path: use valid percent"),
            ("&host=%0A", "host: use valid percent"),
            ("&allowInsecure=1", "allowInsecure: unsupported"),
            (
                "&private-key=private-value",
                "Query parameter #2 has an unsupported name",
            ),
            ("&pcs=private-value", "pcs: each SHA-256 pin"),
            ("&fp=private-value", "fp: expected"),
        ] {
            let link = format!("trojan://secret@edge.example:443?type=ws{suffix}");
            let error = parse(&link).err().unwrap().to_string();
            assert!(error.contains(diagnostic), "{error}");
            for sensitive in ["secret", "edge.example", "private-key", "private-value"] {
                assert!(!error.contains(sensitive), "{error}");
            }
        }
        for credential in ["", "pa:ss", "pass:", "%FF", "%0D", "p%ZZ", "a@b"] {
            let link = format!("trojan://{credential}@edge.example:443");
            assert!(
                !parse(&link)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("edge.example")
            );
        }
    }

    #[test]
    fn security_guidance_follows_the_selected_transport() {
        for network in ["ws", "httpupgrade", "kcp"] {
            let link = format!("vless://test@private.invalid:443?type={network}");
            for query in ["", "&security=unknown"] {
                let error = parse(&format!("{link}{query}")).err().unwrap().to_string();
                assert!(
                    error.contains("none or tls") && !error.contains("reality"),
                    "{error}"
                );
            }
            let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
            let error = parse(&format!("{link}&security=reality&pbk={key}"))
                .err()
                .unwrap()
                .to_string();
            assert!(
                error.contains("security: REALITY requires") && !error.contains("pbk:"),
                "{error}"
            );
        }
    }

    #[test]
    fn independent_rules_share_one_rejection() {
        for (query, expected) in [
            (
                "type=xhttp&security=tls&encryption=bad&flow=vision&fp=bad&pcs=short&host=a%20b&path=no&mode=bad&seed=x&mtu=40",
                &[
                    "encryption:",
                    "flow:",
                    "fp:",
                    "pcs:",
                    "host:",
                    "path:",
                    "mode:",
                    "seed:",
                    "mtu:",
                ][..],
            ),
            (
                "type=grpc&security=tls&unknown-secret=secret&fp=%FF&mode=bad&authority=a%20b",
                &[
                    "parameter #3",
                    "fp: use valid percent",
                    "mode:",
                    "authority:",
                ][..],
            ),
            (
                "type=ws&security=tls&ed=bogus&eh=other",
                &["ed: expected", "eh:"][..],
            ),
            (
                "type=kcp&security=tls&seed=x&mtu=1&tti=0",
                &["seed:", "mtu:", "tti:"][..],
            ),
            (
                "type=raw&security=reality&headerType=http&host=%20&path=relative&pbk=short&sid=z&spx=no",
                &["host:", "path:", "pbk:", "sid:", "spx:"][..],
            ),
        ] {
            let link = format!("vless://test@private.invalid:443?{query}");
            let error = parse(&link).err().unwrap().to_string();
            for rule in expected {
                assert!(error.contains(rule), "{error}");
            }
        }
    }

    #[test]
    fn duplicate_security_is_sanitized_and_leaves_existing_catalog_unchanged() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("catalog");
        let store = Store::open(path.clone()).unwrap();
        let link = format!("vless://{CREDENTIAL}@edge.example.invalid:443?security=tls");
        let doc = format!("[profiles.Existing]\nurl='{link}'");
        let saved = store.save(&store.named().unwrap(), &doc).unwrap();
        let before = std::fs::read(path.join("profiles-v1.toml")).unwrap();
        let error = store
            .save(
                &saved,
                &doc.replace(&link, &format!("{link}&security=reality")),
            )
            .err()
            .unwrap()
            .to_string();
        assert!(!error.contains(CREDENTIAL));
        assert_eq!(
            std::fs::read(path.join("profiles-v1.toml")).unwrap(),
            before
        );
    }

    #[test]
    fn empty_optional_tls_and_reality_fields_use_engine_defaults() {
        for (base, optional) in [
            (
                "trojan://fixture@localhost:443?security=tls",
                "&pcs=&ech=&vcn=",
            ),
            (
                "trojan://fixture@localhost:443?security=reality&pbk=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
                "&spx=&pqv=",
            ),
        ] {
            assert_eq!(
                parse(base).unwrap().bytes,
                parse(&format!("{base}{optional}")).unwrap().bytes
            );
        }
    }
}
