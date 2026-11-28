use std::{fs, process::Command};
#[test]
fn status_and_down_do_not_bootstrap() {
    let dir = std::env::temp_dir().join(format!("moth-absent-{}", std::process::id()));
    for args in [vec!["status", "--json"], vec!["down"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", &dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Daemon unavailable"));
        assert!(fs::symlink_metadata(&dir).is_err());
    }
}

#[test]
fn usage_errors_omit_untrusted_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_moth"))
        .args(["unexpected-fixture-secret"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture-secret"));
}

#[test]
fn observation_commands_validate_origins_and_do_not_bootstrap() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        vec!["observe", "--json"],
        vec!["check", "--origin", "https://example.invalid"],
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(!dir.path().join("run/control.sock").exists());
    }
}

#[test]
fn tui_rejects_nonterminal_without_escape_sequences() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_moth"))
        .arg("tui")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("terminal"));
}

#[test]
fn unsafe_ancestor_is_rejected_by_both_private_stores() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let parent = root.path().join("writable");
    fs::create_dir(&parent).unwrap();
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o777)).unwrap();
    let private = parent.join("private");
    for (variable, args, diagnostic) in [
        (
            "MOTH_RUNTIME_DIR",
            vec!["status"],
            "Cannot verify the daemon endpoint",
        ),
        (
            "MOTH_CATALOG_DIR",
            vec!["profile", "list"],
            "Check the catalog directory ownership and permissions.",
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env(variable, &private)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains(diagnostic));
        assert!(!private.exists());
    }
}

#[test]
fn refused_private_socket_preserves_identity_and_reports_unknown_proxy_state() {
    use std::{
        os::unix::{
            fs::{DirBuilderExt, MetadataExt, PermissionsExt},
            net::UnixListener,
        },
        time::{Duration, Instant},
    };

    let root = tempfile::tempdir().unwrap();
    let runtime = root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let socket = runtime.join("control.sock");
    drop(UnixListener::bind(&socket).unwrap());
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    let identity = fs::symlink_metadata(&socket).unwrap();
    let config = root.path().join("private-config.json");
    fs::write(&config, br#"{
        "inbounds": [{"protocol":"socks","listen":"127.0.0.1","port":1080,"settings":{"auth":"noauth"}}],
        "outbounds": [{"protocol":"trojan","settings":{"address":"example.invalid","port":443,"password":"fixture-secret"},
            "streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid"}}}]
    }"#).unwrap();
    for args in [
        vec!["status", "--json"],
        vec!["down"],
        vec!["up", "--config", config.to_str().unwrap()],
    ] {
        let start = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", &runtime)
            .args(args)
            .output()
            .unwrap();
        assert!(start.elapsed() < Duration::from_secs(6));
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let diagnostic = String::from_utf8_lossy(&out.stderr);
        assert!(
            diagnostic.contains("Daemon control socket is unreachable"),
            "{diagnostic}"
        );
        assert!(
            diagnostic.contains("Proxy state is unknown"),
            "{diagnostic}"
        );
        assert!(
            diagnostic.contains("Inspect the runtime endpoint before retrying"),
            "{diagnostic}"
        );
        assert!(!diagnostic.contains(runtime.to_str().unwrap()));
        assert!(!diagnostic.contains("private-config.json"));
        assert!(!diagnostic.contains("fixture-secret"));
        let after = fs::symlink_metadata(&socket).unwrap();
        assert_eq!((after.dev(), after.ino()), (identity.dev(), identity.ino()));
        assert!(!runtime.join("daemon.lock").exists());
    }
}

#[test]
fn unsafe_entry_is_preserved_without_bootstrapping() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    let root = tempfile::tempdir().unwrap();
    let runtime = root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let endpoint = runtime.join("control.sock");
    fs::write(&endpoint, b"fixture-owned file").unwrap();
    let before = fs::symlink_metadata(&endpoint).unwrap();
    for args in [vec!["status", "--json"], vec!["down"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", &runtime)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Cannot verify the daemon endpoint"));
        let after = fs::symlink_metadata(&endpoint).unwrap();
        assert_eq!((before.dev(), before.ino()), (after.dev(), after.ino()));
        assert_eq!(fs::read(&endpoint).unwrap(), b"fixture-owned file");
        assert!(!runtime.join("daemon.lock").exists());
    }
}

#[test]
fn lost_mutation_reply_does_not_replay_the_request() {
    use std::{
        io::{ErrorKind, Read},
        os::unix::{
            fs::{DirBuilderExt, PermissionsExt},
            net::UnixListener,
        },
        process::Stdio,
        time::{Duration, Instant},
    };

    let root = tempfile::tempdir().unwrap();
    let runtime = root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let endpoint = runtime.join("control.sock");
    let listener = UnixListener::bind(&endpoint).unwrap();
    fs::set_permissions(&endpoint, fs::Permissions::from_mode(0o600)).unwrap();
    listener.set_nonblocking(true).unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_moth"))
        .env("MOTH_RUNTIME_DIR", &runtime)
        .arg("down")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(err) if err.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(err) => panic!("Mutation never reached the fixture peer: {err}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut header = [0; 4];
    stream.read_exact(&mut header).unwrap();
    let expected = br#"{"command":"down","version":1}"#;
    assert_eq!(u32::from_be_bytes(header) as usize, expected.len());
    let mut request = vec![0; expected.len()];
    stream.read_exact(&mut request).unwrap();
    assert_eq!(request, expected);
    drop(stream);

    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("Reply unavailable after submission. Check moth status before retrying.")
    );
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
}
