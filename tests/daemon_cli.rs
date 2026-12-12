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
fn removed_observation_commands_do_not_bootstrap() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        vec!["daemon"],
        vec!["daemon", "fixture-secret"],
        vec!["observe", "--json"],
        vec!["check", "--origin", "https://example.invalid"],
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(!dir.path().join("run/control.sock").exists());
    }
}

#[test]
fn tui_rejects_nonterminal_without_escape_sequences() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_moth"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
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
            vec!["logs"],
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
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
    let catalog = root.path().join("catalog");
    let store = moth_profiles::catalog::Store::open(catalog.clone()).unwrap();
    store
        .save(
            &store.named().unwrap(),
            &format!(
                "[profiles.fixture]\nfile={}\n",
                toml::Value::String(config.to_str().unwrap().into())
            ),
        )
        .unwrap();
    for args in [
        vec!["status", "--json"],
        vec!["down"],
        vec!["daemon", "up"],
        vec!["daemon", "down"],
        vec!["up", "fixture"],
    ] {
        let start = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", &runtime)
            .env("MOTH_CATALOG_DIR", root.path().join("catalog"))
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
    for args in [
        vec!["status", "--json"],
        vec!["down"],
        vec!["daemon", "up"],
        vec!["daemon", "down"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", &runtime)
            .env("MOTH_CATALOG_DIR", root.path().join("catalog"))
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

#[test]
fn named_commands_negotiate_before_disclosing_input_to_an_old_daemon() {
    use std::{
        io::{Read, Write},
        os::unix::{
            fs::{DirBuilderExt, PermissionsExt},
            net::UnixListener,
        },
        process::Stdio,
        time::Duration,
    };
    let root = tempfile::tempdir().unwrap();
    let store = moth_profiles::catalog::Store::open(root.path().join("catalog")).unwrap();
    store
        .save(
            &store.named().unwrap(),
            "[profiles.office]\nurl='trojan://fixture-secret@edge.invalid:443'",
        )
        .unwrap();
    let runtime = root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let path = runtime.join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    for args in [
        ["up", "office"],
        ["ping", "office"],
        ["daemon", "up"],
        ["daemon", "down"],
    ] {
        let child = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", store.path())
            .env("MOTH_RUNTIME_DIR", &runtime)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut prefix = [0u8; 4];
        stream.read_exact(&mut prefix).unwrap();
        let expected = if args[0] == "daemon" {
            br#"{"command":"hello","version":7}"#
        } else {
            br#"{"command":"hello","version":5}"#
        };
        assert_eq!(u32::from_be_bytes(prefix) as usize, expected.len());
        let mut hello = vec![0; expected.len()];
        stream.read_exact(&mut hello).unwrap();
        assert_eq!(hello, expected);
        let rejection = br#"{"version":1,"result":{"Err":"invalid_frame"}}"#;
        stream
            .write_all(&(rejection.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(rejection).unwrap();
        let mut remaining = Vec::new();
        stream.read_to_end(&mut remaining).unwrap();
        assert!(remaining.is_empty());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(
            out.stdout.is_empty()
                && message.contains("old daemon")
                && !message.contains("fixture-secret")
        );
    }
}

#[test]
fn misplaced_known_option_identifies_its_command_without_echoing_input() {
    for args in [
        vec!["ping", "private-fixture", "--json"],
        vec!["up", "--json", "private-fixture"],
        vec!["logs", "--version"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .args(&args)
            .output()
            .unwrap();
        let message = String::from_utf8(out.stderr).unwrap();
        let invocation = if args.contains(&"--json") {
            "moth status --json"
        } else {
            "moth --version"
        };
        assert_eq!(out.status.code(), Some(2));
        assert!(
            message.contains(&format!("moth {}", args[0])) && message.contains(invocation),
            "{message}"
        );
        assert!(out.stdout.is_empty() && !message.contains("private-fixture"));
    }
}

#[tokio::test]
async fn lost_start_reply_identifies_the_submitted_operation() {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use tokio::{
        net::UnixListener,
        time::{Duration, timeout},
    };
    let dir = tempfile::tempdir().unwrap();
    let store = moth_profiles::catalog::Store::open(dir.path().join("profiles")).unwrap();
    store
        .save(
            &store.named().unwrap(),
            "[profiles.office]\nurl='trojan://fixture-secret@private.invalid:443'",
        )
        .unwrap();
    let runtime = dir.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let socket = runtime.join("control.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600)).unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_moth"));
    child
        .env("MOTH_RUNTIME_DIR", runtime)
        .env("MOTH_CATALOG_DIR", store.path())
        .args(["up", "office"])
        .kill_on_drop(true);
    let peer = async {
        let (stream, _) = listener.accept().await.unwrap();
        let (seen, admitted) = tokio::sync::oneshot::channel();
        let serve = moth_transport::server::serve_request(stream, async move |request| {
            assert!(matches!(request, moth_transport::ipc::Request::Activate(_)));
            seen.send(()).unwrap();
            std::future::pending().await
        });
        tokio::select! {
            _ = serve => panic!("Peer closed before start"),
            res = admitted => res.unwrap(),
        }
    };
    let (out, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(child.output(), peer)
    })
    .await
    .unwrap();
    let out = out.unwrap();
    let message = String::from_utf8(out.stderr).unwrap();
    for part in ["start request", "unknown", "moth status before retrying"] {
        assert!(message.contains(part), "{message}");
    }
    assert!(out.stdout.is_empty() && !message.contains("fixture-secret"));
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn explicit_daemon_without_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .env("MOTH_CATALOG_DIR", dir.path().join("empty"))
            .args(args)
            .output()
            .unwrap()
    };
    let (a, b) = std::thread::scope(|s| {
        let first = s.spawn(|| run(&["daemon", "up"]));
        (run(&["daemon", "up"]), first.join().unwrap())
    });
    let status = run(&["status", "--json"]);
    let stop = run(&["daemon", "down"]);
    for out in [a, b] {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("running"));
    }
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&status.stdout).unwrap()["phase"],
        "disconnected"
    );
    assert!(stop.status.success());
    assert!(!dir.path().join("run/control.sock").exists());
    assert!(run(&["daemon", "down"]).status.success());
}
