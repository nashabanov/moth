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
        "&headerType=http",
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
    cfg["outbounds"][0]["streamSettings"]["xhttpSettings"]["extra"] = serde_json::json!({});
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
