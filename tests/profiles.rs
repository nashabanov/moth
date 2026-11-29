use std::{fs, process::Command};
const CONFIG: &str = r#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],"outbounds":[{"protocol":"trojan","settings":{"address":"example.invalid","port":443,"password":"fixture-secret"}}]}"#;
const LINK: &str =
    "vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?security=tls&type=tcp";
#[test]
fn share_link_goldens_match_strict_engine_inputs() {
    use serde_json::{Value, json};
    let base = "vless://01234567-89ab-4def-8123-456789abcdef@EXAMPLE.invalid:443?";
    let pin = "aa".repeat(32);
    let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    for (query, stream, vision) in [
        (
            format!("security=tls&type=tcp&pcs={pin}"),
            json!({"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid","pinnedPeerCertSha256":pin}}),
            false,
        ),
        (
            format!("security=reality&pbk={key}&sid=AB&flow=xtls-rprx-vision"),
            json!({"network":"raw","security":"reality","realitySettings":{"serverName":"example.invalid","password":key,"shortId":"ab","fingerprint":"chrome"}}),
            true,
        ),
        (
            "security=tls&type=xhttp&mode=packet-up&host=example.invalid&path=%2Ftest".into(),
            json!({"network":"xhttp","security":"tls","tlsSettings":{"serverName":"example.invalid"},"xhttpSettings":{"host":"example.invalid","path":"/test","mode":"packet-up"}}),
            false,
        ),
    ] {
        let input = moth_profiles::vless::parse(&format!("{base}{query}")).unwrap();
        let mut server = json!({"address":"example.invalid","port":443,"encryption":"none","id":"01234567-89ab-4def-8123-456789abcdef"});
        if vision {
            server["flow"] = json!("xtls-rprx-vision");
        }
        let expected = json!({"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080,"settings":{"auth":"noauth","udp":false}}],"outbounds":[{"protocol":"vless","settings":server,"streamSettings":stream}]});
        assert_eq!(
            serde_json::from_slice::<Value>(&input.bytes).unwrap(),
            expected
        );
        assert!(moth_xray::config::endpoint(&input.bytes).is_ok());
    }
}

#[test]
#[ignore = "requires installed Xray 26.11.9 and Python 3.11+"]
fn local_xray_peers() {
    assert!(
        Command::new("python3")
            .args(["tests/fixtures/profile_peer.py", env!("CARGO_BIN_EXE_moth")])
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn catalog_serializes_writers_and_preserves_captured_bytes() {
    use moth_profiles::catalog::Store;
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("store")).unwrap();
    let base = store.named().unwrap();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    store
                        .save(&base, &format!("[profiles.office]\nurl='{LINK}'"))
                        .is_ok()
                })
            })
            .collect();
        assert_eq!(
            workers
                .into_iter()
                .map(|w| w.join().unwrap())
                .filter(|v| *v)
                .count(),
            1
        );
    });
    let saved = store.named().unwrap();
    let pinned = saved.resolve("office").unwrap();
    store.save(&saved, "").unwrap();
    assert_eq!(
        pinned.bytes,
        moth_profiles::share_link::parse(LINK).unwrap().bytes
    );
}

#[test]
fn equivalent_raw_defaults_normalize_and_invalid_combinations_are_rejected() {
    let canonical = moth_profiles::vless::parse(LINK).unwrap();
    let explicit = format!("{LINK}&sni=EXAMPLE.INVALID&headerType=none&encryption=none&flow=");
    assert!(moth_profiles::vless::parse(&explicit).is_ok_and(|p| p == canonical));
    for query in [
        "&path=/secret",
        "&sni=bad..host",
        "&headerType=unknown",
        "&flow=unsupported",
        "&allowInsecure=1",
        "&unknown=%GG",
    ] {
        assert!(moth_profiles::vless::parse(&format!("{LINK}{query}")).is_err());
    }
    let input = moth_profiles::vless::parse(&LINK.replace(
        "type=tcp",
        "type=xhttp&path=/&host=example.invalid&mode=packet-up",
    ))
    .unwrap();
    let mut cfg: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
    cfg["outbounds"][0]["settings"]["flow"] = serde_json::json!("xtls-rprx-vision");
    assert!(moth_xray::config::endpoint(&serde_json::to_vec(&cfg).unwrap()).is_err());
    cfg["outbounds"][0]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("flow");
    cfg["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"] =
        serde_json::json!({"unknown":true});
    assert!(moth_xray::config::endpoint(&serde_json::to_vec(&cfg).unwrap()).is_err());
}

#[test]
fn http_profile_roundtrip_and_inbound_bounds() {
    use moth_profiles::catalog::Store;
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("store")).unwrap();
    let cfg = CONFIG.replace("socks", "http");
    let file = store.path().join("inbound.json");
    fs::write(&file, &cfg).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let saved = store
        .save(
            &store.named().unwrap(),
            "[profiles.http]\nfile='inbound.json'",
        )
        .unwrap();
    assert_eq!(&*saved.resolve("http").unwrap().bytes, cfg.as_bytes());
    for bad in [
        cfg.replace("127.0.0.1", "0.0.0.0"),
        cfg.replace("\"http\"", "\"http\",\"settings\":{\"auth\":\"noauth\"}"),
        cfg.replace("\"inbounds\":[", "\"inbounds\":[{},"),
    ] {
        assert!(moth_xray::config::endpoint(bad.as_bytes()).is_err());
    }
}

#[test]
#[ignore = "requires installed Xray 26.11.9, openssl, curl and a pseudo-terminal"]
fn named_terminal_verification_workflow() {
    assert!(
        Command::new("python3")
            .args([
                "tests/fixtures/verification_workflow.py",
                env!("CARGO_BIN_EXE_moth")
            ])
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn grpc_accepts_empty_and_omitted_service_names() {
    for suffix in ["&serviceName=", ""] {
        let link = format!(
            "trojan://demo@localhost:443?type=grpc&mode=gun&security=reality&fp=safari&sni=localhost&pbk=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA{suffix}"
        );
        let input = moth_profiles::share_link::parse(&link).unwrap();
        let config: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
        assert_eq!(
            config["outbounds"][0]["streamSettings"]["grpcSettings"]["serviceName"],
            ""
        );
    }
}

#[test]
fn expanded_links_preserve_engine_options() {
    use serde_json::json;
    for (link, key, expected) in [
        (
            "trojan://demo@localhost:443?type=mkcp&security=none&mtu=1350&tti=30",
            "kcpSettings",
            json!({"mtu":1350,"tti":30}),
        ),
        (
            "trojan://demo@localhost:443?type=gun&serviceName=test&mode=multi",
            "grpcSettings",
            json!({"authority":"","serviceName":"test","multiMode":true}),
        ),
        (
            "vless://test%40user@localhost:443?security=tls",
            "tlsSettings",
            json!({"serverName":"localhost"}),
        ),
    ] {
        let input = moth_profiles::share_link::parse(link).unwrap();
        let config: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
        assert_eq!(config["outbounds"][0]["streamSettings"][key], expected);
        if link.starts_with("vless") {
            assert_eq!(config["outbounds"][0]["settings"]["id"], "test@user");
        }
    }
}

#[test]
fn inline_settings_are_checked_before_publication() {
    let base = "trojan://test@example.invalid:443?";
    for suffix in [
        "type=xhttp&extra=%7B%22xPaddingBytes%22%3A%22100-200%22%7D",
        "type=kcp&fm=%7B%22udp%22%3A%5B%7B%22type%22%3A%22salamander%22%2C%22settings%22%3A%7B%22password%22%3A%22demo%22%7D%7D%5D%7D",
        "type=raw&fm=%7B%22tcp%22%3A%5B%7B%22type%22%3A%22sudoku%22%2C%22settings%22%3A%7B%22password%22%3A%22demo%22%7D%7D%5D%7D",
        "type=raw&headerType=http&host=localhost&path=/demo",
        "type=raw&vcn=localhost&fp=qq&alpn=h2,fixture",
        "type=ws&ed=1024&eh=Sec-WebSocket-Protocol&path=%2Fdemo%3Fkeep%3Done",
    ] {
        assert!(
            moth_profiles::share_link::parse(&format!("{base}{suffix}")).is_ok(),
            "{suffix}"
        );
    }
    for suffix in [
        "type=xhttp&extra=%7B%22xPaddingBytes%22%3A1%2C%22xPaddingBytes%22%3A2%7D",
        "type=ws&ed=512&path=%2Fdemo%3Fed%3D256",
        "type=ws&eh=X-Unsupported",
        "type=raw&ech=https://example.invalid",
        "type=kcp&tti=9",
    ] {
        assert!(
            moth_profiles::share_link::parse(&format!("{base}{suffix}")).is_err(),
            "{suffix}"
        );
    }
}

#[test]
fn local_xhttp_json_accepts_flat_options_and_rejects_ambiguous_overrides() {
    use serde_json::{Value, json};
    let input = moth_profiles::share_link::parse("trojan://test@localhost:443?type=xhttp").unwrap();
    let mut value: Value = serde_json::from_slice(&input.bytes).unwrap();
    value["outbounds"][0]["streamSettings"]["xhttpSettings"]["xPaddingBytes"] = json!("100-200");
    assert!(moth_xray::config::endpoint(&serde_json::to_vec(&value).unwrap()).is_ok());
    value["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"] =
        json!({"xPaddingBytes":400});
    assert!(moth_xray::config::endpoint(&serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn rejects_external_and_shadowed_nested_settings_in_both_input_forms() {
    use serde_json::{Value, json};
    let link = "trojan://matrix-secret@localhost:443?type=xhttp&mode=packet-up";
    let input = moth_profiles::share_link::parse(link).unwrap();
    let mut local: Value = serde_json::from_slice(&input.bytes).unwrap();
    for extra in [
        json!({"downloadSettings":{"network":"xhttp","address":"localhost","port":80,"security":"tls","tlsSettings":{"echConfigList":"https://example.invalid/"},"xhttpSettings":{"host":"","path":"/","mode":"auto"}}}),
        json!({"xmux":{"maxConnections":1,"maxConcurrency":2}}),
        json!({"headers":{"Host":"example.invalid"}}),
        json!({"headers":{"X-Name":"value","x-name":"shadowed"}}),
        json!({"xPaddingBytes":"16-2"}),
        json!({"xPaddingBytes":2147483648u64}),
    ] {
        local["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"] = extra.clone();
        assert!(moth_xray::config::endpoint(&serde_json::to_vec(&local).unwrap()).is_err());
        let encoded = extra
            .to_string()
            .bytes()
            .map(|b| format!("%{b:02X}"))
            .collect::<String>();
        let error = moth_profiles::share_link::parse(&format!("{link}&extra={encoded}"))
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("extra") && !error.contains("matrix-secret"));
    }
}

#[test]
fn file_and_link_inputs_reject_duplicate_websocket_early_data() {
    let input =
        moth_profiles::share_link::parse("trojan://fixture@example.invalid:443?type=ws").unwrap();
    let mut config: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
    config["outbounds"][0]["streamSettings"]["wsSettings"]["path"] =
        serde_json::json!("/socket?ed=3&%65d=4");
    assert!(moth_xray::config::endpoint(&serde_json::to_vec(&config).unwrap()).is_err());
}

#[test]
fn incompatible_split_and_raw_header_inputs_identify_the_setting_family() {
    for (suffix, field) in [
        ("type=raw&headerType=http&path=relative", "path"),
        ("type=raw&headerType=http&host=bad%20host", "host"),
        ("type=raw&vcn=fromMitm", "vcn"),
    ] {
        let message = moth_profiles::share_link::parse(&format!(
            "trojan://secret@example.invalid:443?{suffix}"
        ))
        .err()
        .unwrap()
        .to_string();
        assert!(message.contains(field) && !message.contains("secret"));
    }
}

#[test]
fn libxray_mask_preserves_inactive_null_members() {
    use serde_json::json;
    let mask = json!({"tcp":null, "quicParams":null, "udp":[{"type":"salamander","settings":{"password":"fixture"}}]});
    let raw = mask.to_string();
    let encoded = raw.bytes().map(|b| format!("%{b:02X}")).collect::<String>();
    let input = moth_profiles::share_link::parse(&format!(
        "trojan://fixture@localhost:443?type=kcp&fm={encoded}"
    ))
    .unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
    assert_eq!(saved["outbounds"][0]["streamSettings"]["finalmask"], mask);
}
