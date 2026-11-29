use std::{net::TcpListener, process::Command};

#[test]
fn disconnected_tcp_ping_uses_saved_remote_endpoint() {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let store = moth_profiles::catalog::Store::open(dir.path().join("catalog")).unwrap();
    let config = format!(
        r#"{{"inbounds":[{{"protocol":"socks","listen":"127.0.0.1","port":1080}}],"outbounds":[{{"protocol":"trojan","settings":{{"address":"localhost","port":{port},"password":"fixture-secret"}}}}]}}"#
    );
    let input = moth_core::lifecycle::Input::new(config.into_bytes(), dir.path().into());
    let profile = moth_profiles::catalog::Profile::manual("Fixture".into(), input).unwrap();
    let id = store.add(profile).unwrap().to_string();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", dir.path().join("catalog"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .args(["ping", "--profile", &id])
            .args(args)
            .output()
            .unwrap()
    };
    for args in [&[][..], &["--method", "tcp"][..]] {
        let result = cli(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let output = String::from_utf8(result.stdout).unwrap();
        assert!(output.starts_with("TCP "));
        assert!(output.contains(" ms at "));
    }
    #[cfg(target_os = "macos")]
    {
        let result = cli(&["--method", "icmp"]);
        if result.status.success() {
            let output = String::from_utf8(result.stdout).unwrap();
            assert!(output.starts_with("ICMP ") && output.contains(" ms at "));
        } else {
            let error = String::from_utf8(result.stderr).unwrap();
            assert!(error.contains("ICMP: ICMP permission denied."), "{error}");
        }
    }
    let result = cli(&["--method", "proxy", "--origin", "https://localhost"]);
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr)
            .contains("requires the selected profile revision to be active")
    );
    assert!(!dir.path().join("run").exists());
}

#[test]
fn ping_help_lists_explicit_methods() {
    let result = Command::new(env!("CARGO_BIN_EXE_moth"))
        .args(["ping", "--help"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let help = String::from_utf8(result.stdout).unwrap();
    assert!(help.contains("tcp, icmp, proxy"));
}
