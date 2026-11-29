use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn cli(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_moth"))
        .env("MOTH_CATALOG_DIR", root.join("catalog"))
        .env("MOTH_RUNTIME_DIR", root.join("run"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn settings_are_validated_privately_before_any_request() {
    let root = tempfile::tempdir().unwrap();
    let absent_default = cli(root.path(), &["up"]);
    assert_eq!(absent_default.status.code(), Some(2));
    let settings = root.path().join("settings.toml");
    let explicit = settings.to_str().unwrap();
    let missing = cli(root.path(), &["--settings", explicit, "status"]);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("Settings file is missing"));

    for (contents, message) in [
        (
            "[session]\nfields = [\"private-value\"]",
            "Invalid settings TOML",
        ),
        ("[keys]\nstop = \"q\"", "Settings key bindings collide"),
        ("[keys]\nstop = \"Ctrl-C\"", "Invalid settings key binding"),
        (
            "[connection]\nlink = \"private-value",
            "Invalid settings TOML",
        ),
        (
            "[connection]\nlink = \"private-value\"",
            "Settings with a connection link require",
        ),
    ] {
        fs::write(&settings, contents).unwrap();
        fs::set_permissions(&settings, fs::Permissions::from_mode(0o644)).unwrap();
        let out = cli(root.path(), &["status", "--settings", explicit]);
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(message), "{stderr}");
        assert!(!stderr.contains("private-value"), "{stderr}");
    }
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o600)).unwrap();
    let invalid_link = cli(root.path(), &["up", "--settings", explicit]);
    let stderr = String::from_utf8_lossy(&invalid_link.stderr);
    assert!(stderr.contains("Invalid share link in settings connection.link."));
    assert!(!stderr.contains("private-value"));
    assert!(!root.path().join("catalog").exists());
    assert!(!root.path().join("run").exists());
}

#[test]
fn bare_up_submits_an_unsaved_share_link_and_explicit_inputs_take_precedence() {
    use moth_core::lifecycle::{Phase, Snapshot};
    use moth_transport::ipc::Status;
    use serde_json::{Value, json};
    use std::{
        io::{Read, Write},
        os::unix::{fs::DirBuilderExt, net::UnixListener},
        time::{Duration, Instant},
    };

    let root = tempfile::tempdir().unwrap();
    let runtime = root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let socket = runtime.join("control.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let submit = |args: &[&str]| -> (Value, Value) {
        let child = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", root.path().join("catalog"))
            .env("MOTH_RUNTIME_DIR", &runtime)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => {
                    let out = child.wait_with_output().unwrap();
                    panic!(
                        "No startup request submitted: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut length = [0; 4];
        stream.read_exact(&mut length).unwrap();
        let mut header = vec![0; u32::from_be_bytes(length) as usize];
        stream.read_exact(&mut header).unwrap();
        let header: Value = serde_json::from_slice(&header).unwrap();
        let mut body = vec![0; header["length"].as_u64().unwrap() as usize];
        stream.read_exact(&mut body).unwrap();
        let reply = serde_json::to_vec(
            &json!({"version": 1, "result": {"Ok": Status::from(Snapshot {
                phase: Phase::Connected,
                ..Default::default()
            })}}),
        )
        .unwrap();
        stream
            .write_all(&(reply.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(&reply).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        (header, serde_json::from_slice(&body).unwrap())
    };

    let catalog = root.path().join("catalog");
    fs::DirBuilder::new().mode(0o700).create(&catalog).unwrap();
    let settings = catalog.join("settings.toml");
    fs::write(&settings, "[connection]\nlink = \"vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?type=tcp&security=tls\"").unwrap();
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o600)).unwrap();
    let (header, body) = submit(&["up"]);
    assert_eq!(header["command"], "session_input");
    assert_eq!(header["source"], "share_link");
    assert!(header["profile"].is_null());
    assert_eq!(body["outbounds"][0]["protocol"], "vless");
    assert!(!catalog.join("catalog.toml").exists());

    let config = root.path().join("config.json");
    let mut explicit = body;
    explicit["inbounds"][0]["port"] = json!(18437);
    fs::write(&config, explicit.to_string()).unwrap();
    let path = config.to_str().unwrap();
    let (header, body) = submit(&["up", "--config", path]);
    assert_eq!(header["command"], "up");
    assert_eq!(body["inbounds"][0]["port"], 18437);

    let added = cli(
        root.path(),
        &["profile", "add", "--config", path, "--name", "Fixture"],
    );
    assert!(added.status.success());
    let profile = String::from_utf8(added.stdout).unwrap();
    let before = fs::read(catalog.join("catalog.toml")).unwrap();
    let (header, _) = submit(&["up", "--profile", profile.trim()]);
    assert_eq!(header["profile"]["id"], profile.trim());
    assert!(fs::read(catalog.join("catalog.toml")).unwrap() == before);
}
