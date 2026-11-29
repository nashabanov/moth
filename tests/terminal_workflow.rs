use std::{
    fs::{self, OpenOptions},
    io::Write,
    net::TcpListener,
    os::unix::fs::OpenOptionsExt,
    process::{Command, Stdio},
};

#[test]
fn configured_client_can_ping_a_saved_trojan_profile_without_starting_a_session() {
    let root = tempfile::tempdir().unwrap();
    let runtime = root.path().join("run");
    let settings = root.path().join("settings.toml");
    let catalog = root.path().join("catalog");
    let peer = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = peer.local_addr().unwrap().port();
    let saved_link =
        format!("trojan://fixture-only@127.0.0.1:{port}?type=ws&path=%2Fprobe&host=localhost");
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&settings)
        .unwrap();
    writeln!(
        file,
        "[connection]\nlink = 'trojan://other-secret@example.invalid:443'"
    )
    .unwrap();
    drop(file);
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_moth"));
        command
            .env("MOTH_RUNTIME_DIR", &runtime)
            .env("MOTH_CATALOG_DIR", &catalog)
            .arg("--settings")
            .arg(&settings);
        command
    };
    let mut import = command()
        .args(["profile", "import", "--stdin", "--name", "Loopback"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(import.stdin.take().unwrap(), "{saved_link}").unwrap();
    let output = import.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "profile import failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let id = String::from_utf8(output.stdout).unwrap();
    let id = id.trim();
    uuid::Uuid::parse_str(id).unwrap();
    let before = fs::read(catalog.join("catalog.toml")).unwrap();

    let ping = command()
        .args(["ping", "--profile", id, "--method", "tcp"])
        .output()
        .unwrap();
    assert!(
        ping.status.success(),
        "TCP ping failed: {}",
        String::from_utf8_lossy(&ping.stderr)
    );
    peer.set_nonblocking(true).unwrap();
    assert!(
        peer.accept().is_ok(),
        "saved profile endpoint received no TCP connection"
    );

    // An explicit picker cannot fall back to the link in settings when stdin is a pipe.
    let pick = command()
        .args(["up", "--pick"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!pick.status.success());
    assert!(!runtime.join("control.sock").exists());
    assert_eq!(fs::read(catalog.join("catalog.toml")).unwrap(), before);
    for bytes in [&ping.stdout, &ping.stderr, &pick.stdout, &pick.stderr] {
        let output = String::from_utf8_lossy(bytes);
        assert!(!output.contains("other-secret") && !output.contains("fixture-only"));
    }
}
