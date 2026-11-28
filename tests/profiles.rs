use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
const CONFIG: &str = r#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1080}],"outbounds":[{"protocol":"trojan","settings":{"address":"example.invalid","port":443,"password":"fixture-secret"}}]}"#;
fn cli(dir: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_moth"))
        .env("MOTH_CATALOG_DIR", dir.join("catalog"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn independent_clients_reopen_saved_profile() {
    let dir = std::env::temp_dir().join(format!("moth-profile-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    fs::write(dir.join("source.json"), CONFIG).unwrap();
    let out = cli(
        &dir,
        &[
            "profile",
            "add",
            "--config",
            "source.json",
            "--name",
            "Office",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let id = String::from_utf8(out.stdout).unwrap();
    fs::remove_file(dir.join("source.json")).unwrap();
    let stored = moth_profiles::catalog::Store::open(dir.join("catalog"))
        .unwrap()
        .lookup(uuid::Uuid::parse_str(id.trim()).unwrap())
        .unwrap();
    assert_eq!(&*stored.bytes, CONFIG.as_bytes());
    assert_eq!(stored.directory, dir.canonicalize().unwrap());
    let list = cli(&dir, &["profile", "list"]);
    assert!(list.status.success());
    let list = String::from_utf8(list.stdout).unwrap();
    assert!(list.contains(id.trim()) && list.contains("Office"));
    assert!(!list.contains("fixture-secret"));
    assert!(
        cli(&dir, &["profile", "remove", id.trim()])
            .status
            .success()
    );
    assert!(cli(&dir, &["profile", "list"]).stdout.is_empty());
}
fn secret_cli(dir: &std::path::Path, args: &[&str], secret: &str) -> Output {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_moth"))
        .env("MOTH_CATALOG_DIR", dir.join("catalog"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(secret.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
const LINK: &str =
    "vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?security=tls&type=tcp";
#[test]
fn stdin_import_is_atomic_and_private() {
    let dir = tempfile::tempdir().unwrap();
    let args = ["profile", "import", "--stdin", "--name", "Test"];
    for bad in [
        format!("{LINK}&security=reality"),
        format!("{LINK}&type=ws"),
        LINK.replace(":443?", ":0?"),
    ] {
        let out = secret_cli(dir.path(), &args, &bad);
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("example.invalid"));
    }
    assert!(cli(dir.path(), &["profile", "list"]).stdout.is_empty());
    assert!(secret_cli(dir.path(), &args, LINK).status.success());
}
#[test]
fn subscription_registration_is_offline_and_private() {
    let dir = tempfile::tempdir().unwrap();
    let out = secret_cli(
        dir.path(),
        &["subscription", "add", "--stdin", "--name", "Lab"],
        "https://example.invalid/sub/private-token",
    );
    assert!(out.status.success());
    let id = String::from_utf8(out.stdout).unwrap();
    let list = cli(dir.path(), &["subscription", "list"]);
    assert!(String::from_utf8_lossy(&list.stdout).contains("Lab"));
    assert!(!String::from_utf8_lossy(&list.stdout).contains("private-token"));
    assert!(
        cli(dir.path(), &["subscription", "remove", id.trim()])
            .status
            .success()
    );
}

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
    use moth_core::lifecycle::Input;
    use moth_profiles::catalog::{Error, Profile, Store};
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("private");
    let store = Store::open(path.clone()).unwrap();
    let context = root.path().canonicalize().unwrap();
    let ids = std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..4 {
            workers.push(scope.spawn(|| {
                store
                    .add(
                        Profile::manual(
                            "Duplicate".into(),
                            Input::new(CONFIG.as_bytes().into(), context.clone()),
                        )
                        .unwrap(),
                    )
                    .unwrap()
            }));
        }
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(store.read().unwrap().profiles.len(), 4);
    let captured = store.lookup(ids[0]).unwrap();
    store
        .update(|c| {
            c.profiles.remove(&ids[0]);
            Ok(())
        })
        .unwrap();
    assert_eq!(&*captured.bytes, CONFIG.as_bytes());
    assert_eq!(captured.directory, context);
    assert!(store.lookup(ids[0]).is_err());
    let file = path.join("catalog.toml");
    let before = fs::read(&file).unwrap();
    assert!(
        store
            .update(|c| {
                c.profiles.clear();
                Err::<(), _>(Error::stage("Injected failure"))
            })
            .is_err()
    );
    assert_eq!(fs::read(&file).unwrap(), before);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.read().is_err());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(
        &file,
        String::from_utf8(before)
            .unwrap()
            .replacen("version = 1", "version = 42", 1),
    )
    .unwrap();
    assert!(store.read().is_err());
}

#[test]
fn local_https_refresh() {
    assert!(
        Command::new("python3")
            .args([
                "-B",
                "tests/fixtures/profile_feed.py",
                env!("CARGO_BIN_EXE_moth")
            ])
            .status()
            .unwrap()
            .success()
    );
}

#[test]
#[ignore = "requires installed Xray and loopback port 1080"]
fn refresh_and_switch_workflow() {
    assert!(
        Command::new("python3")
            .args([
                "-B",
                "tests/fixtures/profile_feed.py",
                env!("CARGO_BIN_EXE_moth"),
                "workflow"
            ])
            .status()
            .unwrap()
            .success()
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
        "&flow=xtls-rprx-vision",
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
    use moth_core::lifecycle::Input;
    use moth_profiles::catalog::{Profile, Store};
    let root = tempfile::tempdir().unwrap();
    let store = Store::open(root.path().join("catalog")).unwrap();
    let cfg = CONFIG.replace("socks", "http");
    let profile =
        Profile::manual("HTTP".into(), Input::new(cfg.as_bytes().into(), "/".into())).unwrap();
    let id = store.add(profile).unwrap();
    assert_eq!(&*store.lookup(id).unwrap().bytes, cfg.as_bytes());
    for bad in [
        cfg.replace("127.0.0.1", "0.0.0.0"),
        cfg.replace("\"http\"", "\"http\",\"settings\":{\"auth\":\"noauth\"}"),
        cfg.replace("\"inbounds\":[", "\"inbounds\":[{},"),
    ] {
        assert!(moth_xray::config::endpoint(bad.as_bytes()).is_err());
    }
}

#[test]
#[ignore = "requires installed Xray, macOS nettop and a pseudo-terminal"]
fn dashboard_http_and_observation_workflow() {
    assert!(
        Command::new("python3")
            .args([
                "-B",
                "tests/fixtures/dashboard_workflow.py",
                env!("CARGO_BIN_EXE_moth")
            ])
            .status()
            .unwrap()
            .success()
    );
}
