use std::{
    fs,
    io::Write,
    net::TcpListener,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "moth-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
        Self(p)
    }
    fn save_profile(&self, path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        let store = moth_profiles::catalog::Store::open(self.0.join("catalog")).unwrap();
        let doc = format!(
            "[profiles.fixture]\nfile={}\n",
            toml::Value::String(path.to_str().unwrap().into())
        );
        store.save(&store.named().unwrap(), &doc).unwrap();
    }
    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_moth"));
        cmd.env("MOTH_CATALOG_DIR", self.0.join("catalog"));
        cmd.env("MOTH_RUNTIME_DIR", self.0.join("run"));
        cmd
    }
    fn status(&self) -> serde_json::Value {
        let out = self.command().args(["status", "--json"]).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stderr.is_empty());
        let status: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(status["version"], 1);
        assert!(status.get("observations").is_none());
        status
    }
    fn signal_daemon(&self, signal: &str) -> Option<()> {
        let socket = self.0.join("run/control.sock");
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        rt.block_on(async {
            let peer = tokio::net::UnixStream::connect(socket).await.ok()?;
            // Signal only the kernel-identified peer of this test's private socket.
            let pid = peer
                .peer_cred()
                .ok()?
                .pid()
                .filter(|pid| *pid > 1 && *pid as u32 != std::process::id())?;
            Command::new("/bin/kill")
                .args([signal, &pid.to_string()])
                .status()
                .ok()?
                .success()
                .then_some(())
        })
    }
    fn await_shutdown(&self) -> bool {
        let socket = self.0.join("run/control.sock");
        let limit = Instant::now() + Duration::from_secs(8);
        while socket.exists() && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(20));
        }
        !socket.exists()
    }
    fn stop_daemon(&self, signal: &str) -> bool {
        !self.0.join("run/control.sock").exists()
            || (self.signal_daemon(signal).is_some() && self.await_shutdown())
    }
    fn config(&self, port: u16) -> PathBuf {
        let path = self.0.join("input.json");
        fs::write(&path,format!(r#"{{"inbounds":[{{"listen":"127.0.0.1","port":{port},"protocol":"socks","settings":{{"auth":"noauth","udp":false}}}}],"outbounds":[{{"protocol":"trojan","settings":{{"servers":[{{"address":"127.0.0.1","port":443,"password":"fixture-secret"}}]}}}}]}}"#)).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if self.stop_daemon("-TERM") {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

fn start_session(f: &Fixture, path: &Path, mode: &str, real: bool) -> Child {
    f.save_profile(path);
    let mut c = f.command();
    if !real && mode != "missing" {
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/xray.py"),
            f.0.join("xray"),
        )
        .unwrap();
        c.env("PATH", &f.0);
    }
    if mode == "missing" {
        c.env("PATH", &f.0);
    }
    fs::write(f.0.join("mode"), mode).unwrap();
    c.env("TMPDIR", &f.0)
        .args(["up", "fixture"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn wait(child: &mut Child) -> std::process::ExitStatus {
    let until = Instant::now() + Duration::from_secs(18);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() > until {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("CLI timed out");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn ready_then_signal(real: bool, signal: &str, mode: &str) {
    let f = Fixture::new();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let path = if mode == "http-ready" {
        http_config(&f, port)
    } else {
        f.config(port)
    };
    if mode == "vless" {
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        json["outbounds"][0] = serde_json::json!({"protocol":"vless","settings":{"vnext":[{"address":"127.0.0.1","port":443,"users":[{"id":"f39b56aa-a622-4a84-8ef0-05d857928227","encryption":"none"}]}]}});
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    }
    let mut child = start_session(&f, &path, mode, real);
    let status = wait(&mut child);
    let out = child.wait_with_output().unwrap();
    assert!(status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let ready = f.status();
    assert_eq!(ready["phase"], "connected");
    assert_eq!(ready["end_to_end"], "untested");
    if mode == "ignore" || mode == "delay" {
        assert!(f.stop_daemon(signal));
    } else {
        let out = f.command().arg("down").output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(f.status()["phase"], "disconnected");
        assert!(f.stop_daemon(signal));
    }
    assert!(path.exists());
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    assert!(
        !fs::read_dir(&f.0)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("moth-config-"))
    );
}
#[test]
fn interrupt_drains_child() {
    ready_then_signal(false, "-INT", "delay");
}
#[test]
fn terminate_escalates_when_child_ignores_term() {
    ready_then_signal(false, "-TERM", "ignore");
}
#[test]
#[ignore = "requires installed Xray on macOS"]
fn real_engine_contract() {
    ready_then_signal(true, "-TERM", "trojan");
    ready_then_signal(true, "-INT", "vless");
}

fn failure(mode: &str, stage: &str) {
    let f = Fixture::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = listener.local_addr().unwrap();
    let path = if mode == "http-exit-probe" {
        http_config(&f, endpoint.port())
    } else {
        f.config(endpoint.port())
    };
    drop(listener);
    let (decoy_release, wait_for_release) = std::sync::mpsc::channel();
    let decoy = if matches!(mode, "foreign" | "foreign-after-launch") {
        let root = f.0.clone();
        let after_launch = mode == "foreign-after-launch";
        let marker = if !after_launch {
            "validating"
        } else {
            "launches"
        };
        Some(std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !root.join(marker).exists() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            let foreign = TcpListener::bind(endpoint).unwrap();
            fs::write(root.join("occupied"), b"").unwrap();
            let (mut stream, _) = foreign.accept().unwrap();
            if after_launch {
                stream.write_all(&[5, 0]).unwrap();
            }
            wait_for_release
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
            let (_stream, _) = foreign.accept().unwrap();
        }))
    } else {
        None
    };
    let mut child = start_session(&f, &path, mode, false);
    assert!(!wait(&mut child).success());
    let output = child.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if let Some(decoy) = decoy {
        let _connection = std::net::TcpStream::connect(endpoint).unwrap();
        decoy_release.send(()).unwrap();
        decoy.join().unwrap();
    }
    if mode == "missing" {
        let expected = "Could not find the Xray executable. Install Xray 26.11.9 on PATH or reinstall the moth-xray formula.";
        let log = f.command().args(["logs", "fixture"]).output().unwrap();
        assert!(log.status.success());
        let history = String::from_utf8(log.stdout).unwrap();
        assert_eq!(history.matches(expected).count(), 1);
        for message in [&text, &history] {
            assert!(message.contains(expected), "{message}");
            assert!(
                !message.contains("fixture-secret") && !message.contains(path.to_str().unwrap())
            );
        }
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(f.status()["failure"], "missing_binary");
    }
    if mode == "invalid" {
        let log = f.command().args(["logs", "fixture"]).output().unwrap();
        let log = String::from_utf8(log.stdout).unwrap();
        assert!(
            log.contains("Configuration accepted") && log.contains("Cleanup complete"),
            "{log}"
        );
        assert!(!log.contains("fixture-secret"));
    }
    if mode == "exit" {
        let log = f.command().args(["logs", "fixture"]).output().unwrap();
        let log = String::from_utf8(log.stdout).unwrap();
        assert!(log.contains("Xray reported a refused connection"), "{log}");
        assert!(!log.contains("fixture-secret"));
    }
    assert!(text.contains(stage), "{text}");
    assert!(!text.contains("fixture-secret"));
    assert!(!text.contains(f.0.to_str().unwrap()));
}
#[test]
fn unsupported_version() {
    failure("unsupported", "first Xray on PATH");
}
#[test]
fn validation_timeout() {
    failure("stall", "xray run -test");
}
#[test]
fn sanitized_validation_failure() {
    failure("invalid", "xray run -test");
}
#[test]
fn foreign_listener() {
    failure("foreign", "port had a listener");
}
#[test]
fn foreign_after_launch_does_not_establish_listener_ownership() {
    failure(
        "foreign-after-launch",
        "Could not verify ownership of the configured loopback proxy listener",
    );
}
#[test]
fn rejected_method() {
    failure("reject", "loopback listener");
}
#[test]
fn early_exit() {
    failure("exit", "engine and port");
}
#[test]
fn launch_uses_validated_snapshot_and_resolved_executable() {
    ready_then_signal(false, "-TERM", "snapshot");
}

#[test]
fn missing_engine() {
    failure("missing", "on PATH");
}
#[test]
fn exit_during_negotiation() {
    failure("exit-probe", "engine and port");
}

#[test]
fn exit_during_http_negotiation() {
    failure("http-exit-probe", "engine and port");
}

fn new_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_for(path: &Path) {
    let end = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        assert!(
            Instant::now() < end,
            "fixture did not reach {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn simultaneous_first_clients_survive_disconnect_and_share_one_child() {
    let f = Fixture::new();
    let path = f.config(new_port());
    let mut first = start_session(&f, &path, "paused", false);
    let mut second = f
        .command()
        .current_dir(&f.0)
        .env("PATH", &f.0)
        .env("TMPDIR", &f.0)
        .args(["up", "fixture"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&f.0.join("validating"));
    let before = f.status();
    assert_eq!(before["phase"], "connecting");
    first.kill().unwrap();
    first.wait().unwrap();
    fs::write(f.0.join("resume"), b"").unwrap();
    let status = wait(&mut second);
    let out = second.wait_with_output().unwrap();
    assert!(status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(f.status()["generation"], before["generation"]);
    assert_eq!(f.status()["phase"], "connected");
    assert_eq!(
        fs::read_to_string(f.0.join("launches"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    assert!(f.command().arg("down").output().unwrap().status.success());
    assert_eq!(f.status()["phase"], "disconnected");
    assert!(f.stop_daemon("-TERM"));
}

#[test]
fn shutdown_retains_failed_file_cleanup_and_accepts_retry() {
    let f = Fixture::new();
    let mut up = start_session(&f, &http_config(&f, new_port()), "http-pause", false);
    wait_for(&f.0.join("probe-started"));
    let snapshot = fs::read_dir(&f.0)
        .unwrap()
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("moth-config-")
        })
        .unwrap()
        .path();
    fs::remove_file(&snapshot).unwrap();
    fs::create_dir(&snapshot).unwrap();
    let failed = f.command().args(["daemon", "down"]).output().unwrap();
    assert!(!wait(&mut up).success());
    assert_eq!(failed.status.code(), Some(1));
    assert!(
        !f.command()
            .args(["daemon", "up"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let status = f.status();
        if status["phase"] == "failed" {
            assert_eq!(status["cleanup_failed"], true);
            assert!(
                status["outstanding"]
                    .as_array()
                    .unwrap()
                    .contains(&serde_json::json!("snapshot"))
            );
            break;
        }
        assert!(Instant::now() < until);
    }
    let human = f.command().arg("status").output().unwrap();
    assert!(human.status.success());
    assert!(human.stderr.is_empty());
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains("failed"));
    assert!(human.contains("Retry moth down"));
    assert!(!human.contains(snapshot.to_str().unwrap()));
    let rejected = f.command().args(["up", "fixture"]).output().unwrap();
    assert!(!rejected.status.success());
    fs::remove_dir(snapshot).unwrap();
    let retry = f.command().args(["daemon", "down"]).output().unwrap();
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    assert!(f.await_shutdown());
}

#[test]
fn partial_requests_expire_and_release_handler_slots() {
    let f = Fixture::new();
    let path = f.config(new_port());
    let mut up = start_session(&f, &path, "delay", false);
    assert!(wait(&mut up).success());
    let mut stalled = Vec::new();
    for _ in 0..32 {
        let mut stream =
            std::os::unix::net::UnixStream::connect(f.0.join("run/control.sock")).unwrap();
        stream.write_all(&[0]).unwrap();
        stalled.push(stream);
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    for mut stream in stalled {
        use std::io::Read;
        stream.set_nonblocking(true).unwrap();
        loop {
            match stream.read(&mut [0; 1]) {
                Ok(0) => break,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10))
                }
                result => panic!("partial frame did not expire: {result:?}"),
            }
        }
    }
    assert_eq!(f.status()["phase"], "connected");
    assert!(f.stop_daemon("-TERM"));
}

#[test]
fn unavailable_bootstrap_has_a_deadline_and_can_be_retried() {
    use std::os::unix::fs::OpenOptionsExt;
    let f = Fixture::new();
    let runtime = f.0.join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(runtime.join("daemon.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert_eq!(
        f.command()
            .args(["daemon", "down"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(1)
    );
    let path = f.config(new_port());
    let mut blocked = start_session(&f, &path, "delay", false);
    let started = Instant::now();
    assert!(!wait(&mut blocked).success());
    assert!(started.elapsed() < Duration::from_secs(9));
    assert!(!runtime.join("control.sock").exists());
    drop(lock);
    let retry = f
        .command()
        .env("PATH", &f.0)
        .env("TMPDIR", &f.0)
        .args(["up", "fixture"])
        .output()
        .unwrap();
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    assert!(f.stop_daemon("-TERM"));
}

#[test]
fn ambiguous_reply_is_reported_without_replaying_down() {
    use std::{
        io::Read,
        os::unix::{fs::PermissionsExt, net::UnixListener},
    };
    let f = Fixture::new();
    let runtime = f.0.join("run");
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let path = runtime.join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let mut client = f
        .command()
        .arg("down")
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    fn check_command(mut peer: &std::os::unix::net::UnixStream, expected: &str) {
        // macOS can inherit nonblocking mode from the listening socket.
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut length = [0; 4];
        peer.read_exact(&mut length).unwrap();
        let mut header = vec![0; u32::from_be_bytes(length) as usize];
        peer.read_exact(&mut header).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&header).unwrap()["command"],
            expected
        );
    }

    listener.set_nonblocking(true).unwrap();
    let accept = || {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match listener.accept() {
                Ok((stream, _)) => return stream,
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("waiting for CLI request: {e}"),
            }
        }
    };
    let peer = accept();
    check_command(&peer, "down");
    // Hold the reply until progress polling overlaps the ambiguous submission.
    let progress = accept();
    check_command(&progress, "status");
    drop(peer);
    assert!(!wait(&mut client).success());
    let output = client.wait_with_output().unwrap();
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("after submission"));
    loop {
        match listener.accept() {
            Ok((extra, _)) => check_command(&extra, "status"),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(e) => panic!("checking for replay: {e}"),
        }
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn stale_socket_is_reported_and_preserved() {
    use std::os::unix::{fs::PermissionsExt, net::UnixListener};
    let f = Fixture::new();
    let dir = f.0.join("run");
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let socket = dir.join("control.sock");
    drop(UnixListener::bind(&socket).unwrap());
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    let out = f.command().args(["status", "--json"]).output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("socket"));
    assert!(socket.exists());
    fs::remove_file(socket).unwrap();
}

fn http_config(f: &Fixture, port: u16) -> PathBuf {
    let path = f.config(port);
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["inbounds"][0] = serde_json::json!({"listen":"127.0.0.1","protocol":"http","port":port});
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    path
}
#[test]
fn http_probe_accepts_owned_listener() {
    ready_then_signal(false, "-TERM", "http-ready");
}
#[test]
fn http_probe_rejects_malformed_local_response_and_settles_cancelled_socket() {
    for mode in ["http-truncated", "http-reject", "http-pause"] {
        let f = Fixture::new();
        let port = new_port();
        let path = http_config(&f, port);
        let mut up = start_session(&f, &path, mode, false);
        if mode == "http-pause" {
            let until = Instant::now() + Duration::from_secs(5);
            while !f.0.join("probe-started").exists() {
                assert!(Instant::now() < until);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(f.command().arg("down").output().unwrap().status.success());
        }
        assert!(!wait(&mut up).success());
        let out = up.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(if mode == "http-pause" {
                "cancelled"
            } else {
                "loopback listener"
            }),
            "{err}"
        );
        assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    }
}
#[test]
fn http_probe_refuses_a_foreign_listener() {
    let f = Fixture::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let path = http_config(&f, listener.local_addr().unwrap().port());
    fs::write(f.0.join("occupied"), "").unwrap();
    let mut up = start_session(&f, &path, "foreign", false);
    assert!(!wait(&mut up).success());
    assert!(
        String::from_utf8_lossy(&up.wait_with_output().unwrap().stderr)
            .contains("port had a listener")
    );
    assert!(!f.0.join("launches").exists());
    assert!(std::net::TcpStream::connect(listener.local_addr().unwrap()).is_ok());
    let status = f.status();
    assert_eq!(status["version"], 1);
    assert_eq!(status["failure"], "endpoint_conflict");
    assert_eq!(status["fault_detail"], "proxy_port_occupied");
}

#[test]
fn named_profile_can_be_reconnected_and_removed_while_serving() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let store_path = f.0.join("profiles");
    let store = moth_profiles::catalog::Store::open(store_path.clone()).unwrap();
    let mut ports = vec![];
    let mut document = String::new();
    for name in ["home", "office"] {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let file = f.config(port);
        let target = store_path.join(format!("{name}.json"));
        fs::rename(file, &target).unwrap();
        fs::set_permissions(target, fs::Permissions::from_mode(0o600)).unwrap();
        ports.push(port);
        document.push_str(&format!("[profiles.{name}]\nfile='{name}.json'\n"));
    }
    let base = store.save(&store.named().unwrap(), &document).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/xray.py"),
        f.0.join("xray"),
    )
    .unwrap();
    fs::write(store_path.join("mode"), "trojan").unwrap();
    let cli = |args: &[&str]| {
        f.command()
            .env("MOTH_CATALOG_DIR", &store_path)
            .env("PATH", &f.0)
            .env("TMPDIR", &f.0)
            .args(args)
            .output()
            .unwrap()
    };
    for (name, port) in ["home", "office"].into_iter().zip(ports) {
        let up = cli(&["up", name]);
        assert!(
            up.status.success(),
            "{}",
            String::from_utf8_lossy(&up.stderr)
        );
        assert!(
            String::from_utf8_lossy(&up.stdout).contains(&format!("socks5://127.0.0.1:{port}"))
        );
        let gen_before = f.status()["generation"].clone();
        assert!(cli(&["up", name]).status.success());
        assert_eq!(gen_before, f.status()["generation"]);
    }
    store.save(&base, "").unwrap();
    assert!(String::from_utf8_lossy(&cli(&["status"]).stdout).contains("office"));
    assert!(cli(&["down"]).status.success());
    assert!(f.stop_daemon("-TERM"));
    let logs = cli(&["logs", "office"]);
    assert!(
        logs.status.success(),
        "{}",
        String::from_utf8_lossy(&logs.stderr)
    );
    let history = String::from_utf8(logs.stdout).unwrap();
    for expected in [
        "office",
        "Configuration accepted",
        "Starting Xray",
        "Local proxy ready",
        "Cleanup complete",
    ] {
        assert!(history.contains(expected), "{history}");
    }
    assert!(!history.contains("fixture-secret"));
}

#[test]
fn explicit_daemon_preserves_then_drains_proxy_and_allows_restart() {
    let f = Fixture::new();
    let port = new_port();
    let path = f.config(port);
    let mut up = start_session(&f, &path, "delay", false);
    assert!(wait(&mut up).success());
    let generation = f.status()["generation"].clone();
    assert!(
        f.command()
            .args(["daemon", "up"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(f.status()["generation"], generation);
    assert!(
        f.command()
            .args(["daemon", "down"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!f.0.join("run/control.sock").exists());
    drop(TcpListener::bind(("127.0.0.1", port)).unwrap());
    assert!(
        f.command()
            .env("PATH", &f.0)
            .env("TMPDIR", &f.0)
            .args(["up", "fixture"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(f.status()["phase"], "connected");
}

fn interrupt_waiter(client: Child) {
    assert!(
        Command::new("/bin/kill")
            .args(["-INT", &client.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(client.wait_with_output().unwrap().status.code(), Some(130));
}

#[test]
fn interrupted_up_waiter_leaves_validation_under_daemon_control() {
    let f = Fixture::new();
    let port = new_port();
    let up = start_session(&f, &f.config(port), "paused", false);
    wait_for(&f.0.join("validating"));
    let generation = f.status()["generation"].clone();
    interrupt_waiter(up);
    assert_eq!(f.status()["phase"], "connecting");
    assert!(f.command().arg("down").output().unwrap().status.success());
    fs::write(f.0.join("resume"), b"").unwrap();
    let status = f.status();
    assert_eq!(status["generation"], generation);
    assert_eq!(status["phase"], "disconnected");
    assert_eq!(status["outstanding"], serde_json::json!([]));
    assert!(!f.0.join("launches").exists());
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn interrupted_down_waiter_leaves_drain_joinable() {
    let f = Fixture::new();
    let port = new_port();
    let mut up = start_session(&f, &f.config(port), "owner-loss-drain", false);
    assert!(wait(&mut up).success());
    let first = f
        .command()
        .arg("down")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for(&f.0.join("draining"));
    assert_eq!(f.status()["phase"], "disconnecting");
    interrupt_waiter(first);
    assert!(f.command().arg("down").output().unwrap().status.success());
    let status = f.status();
    assert_eq!(status["phase"], "disconnected");
    assert_eq!(status["outstanding"], serde_json::json!([]));
    assert!(f.0.join("run/control.sock").exists());
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn shutdown_survives_interrupted_client_and_joins_waiters() {
    let f = Fixture::new();
    let path = f.config(new_port());
    let mut up = start_session(&f, &path, "ignore", false);
    assert!(wait(&mut up).success());
    let stop = || {
        f.command()
            .args(["daemon", "down"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = stop();
    let deadline = Instant::now() + Duration::from_secs(5);
    while f.status()["phase"] != "disconnecting" {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    interrupt_waiter(first);
    assert!(
        !f.command()
            .args(["daemon", "up"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let second = stop();
    let third = stop();
    for child in [second, third] {
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!f.0.join("run/control.sock").exists());
    }
}

#[test]
fn daemon_started_before_first_profile_records_session_history() {
    let f = Fixture::new();
    assert!(
        f.command()
            .env("PATH", &f.0)
            .env("TMPDIR", &f.0)
            .args(["daemon", "up"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let path = f.config(new_port());
    let mut up = start_session(&f, &path, "delay", false);
    assert!(wait(&mut up).success());
    assert!(
        f.command()
            .args(["daemon", "down"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let logs = f.command().args(["logs", "fixture"]).output().unwrap();
    assert!(String::from_utf8_lossy(&logs.stdout).contains("Cleanup complete"));
}

#[test]
fn explicit_control_preserves_socket_after_owner_crash() {
    use std::os::unix::fs::MetadataExt;
    let f = Fixture::new();
    let socket = f.0.join("run/control.sock");
    let mut daemon = f.command().arg("__daemon").spawn().unwrap();
    wait_for(&socket);
    assert_eq!(f.status()["phase"], "disconnected");
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    let original = fs::symlink_metadata(&socket).unwrap().ino();
    let lock = f.0.join("run/daemon.lock");
    let record = fs::read(&lock).unwrap();
    for args in [vec!["status", "--json"], vec!["down"]] {
        let out = f.command().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let diagnostic = String::from_utf8_lossy(&out.stderr);
        assert!(
            diagnostic.contains("Proxy state is unknown"),
            "{diagnostic}"
        );
        assert!(diagnostic.contains("Inspect the runtime endpoint"));
        assert_eq!(fs::read(&lock).unwrap(), record);
        assert_eq!(fs::symlink_metadata(&socket).unwrap().ino(), original);
    }
    for action in ["down", "up"] {
        let out = f.command().args(["daemon", action]).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("socket is unreachable"));
        assert_eq!(fs::symlink_metadata(&socket).unwrap().ino(), original);
    }
    let mut up = start_session(&f, &f.config(new_port()), "normal", false);
    assert!(wait(&mut up).success());
    assert_eq!(f.status()["phase"], "connected");
    assert!(f.stop_daemon("-TERM"));
}

#[test]
fn menu_bridge_tracks_catalog_and_shared_session() {
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader};
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let store = moth_profiles::catalog::Store::open(f.0.join("catalog")).unwrap();
    let mut doc = String::new();
    for name in ["A", "B"] {
        let path = store.path().join(format!("{name}.json"));
        fs::rename(f.config(new_port()), &path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        doc.push_str(&format!("[profiles.{name}]\nfile='{name}.json'\n"));
    }
    let base = store.save(&store.named().unwrap(), &doc).unwrap();
    fs::write(store.path().join("mode"), "trojan").unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/xray.py"),
        f.0.join("xray"),
    )
    .unwrap();
    let launch = || {
        f.command()
            .env("PATH", &f.0)
            .env("TMPDIR", &f.0)
            .arg("__menu")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let mut child = launch();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let refresh = json!({"version":1,"action":"refresh"});
    let mut send = |mut request: Value| {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            writeln!(input, "{request}").unwrap();
            let mut line = String::new();
            assert!(output.read_line(&mut line).unwrap() > 0, "bridge closed");
            assert!(!line.contains("fixture-secret") && !line.contains("input.json"));
            let view: Value = serde_json::from_str(&line).unwrap();
            if view["busy"] != true {
                break view;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(50));
            request = refresh.clone();
        }
    };
    let first = send(refresh.clone());
    assert_eq!(first["state"], "Disconnected");
    assert!(!f.0.join("run/control.sock").exists());
    let select =
        |i: usize| json!({"version":1,"action":"activate","profile":first["rows"][i]["profile"]});
    for (i, name) in [(0, "A"), (1, "B")] {
        let view = send(select(i));
        assert_eq!(view["state"], "Connected", "{view}");
        assert_eq!(f.status()["name"], name);
    }
    let generation = f.status()["generation"].clone();
    assert_eq!(send(select(1))["active"]["name"], "B");
    assert_eq!(f.status()["generation"], generation);
    store.save(&base, "").unwrap();
    let removed = send(select(0));
    assert_eq!(removed["rows"], json!([]));
    assert_eq!(removed["active"]["name"], "B");
    assert!(removed["message"].as_str().unwrap().contains("changed"));
    assert_eq!(f.status()["generation"], generation);
    drop(input);
    assert!(wait(&mut child).success());
    assert_eq!(f.status()["generation"], generation);
    let mut child = launch();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    for action in ["refresh", "down"] {
        writeln!(input, "{}", json!({"version":1,"action":action})).unwrap();
        loop {
            let mut line = String::new();
            assert!(output.read_line(&mut line).unwrap() > 0);
            let view: Value = serde_json::from_str(&line).unwrap();
            if view["busy"] != true {
                assert_eq!(
                    view["state"],
                    if action == "down" {
                        "Disconnected"
                    } else {
                        "Connected"
                    }
                );
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
            writeln!(input, "{refresh}").unwrap();
        }
    }
    assert_eq!(f.status()["phase"], "disconnected");
    drop(input);
    assert!(wait(&mut child).success());
}

#[test]
fn menu_limits_input_and_separates_catalog_errors_from_control() {
    let f = Fixture::new();
    fs::write(f.0.join("catalog"), "fixture-secret").unwrap();
    let mut child = f
        .command()
        .arg("__menu")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(b"{\"version\":1,\"action\":\"refresh\"}\n")
        .unwrap();
    input.write_all(&[b'x'; 1025]).unwrap();
    assert!(!wait(&mut child).success());
    let out = child.wait_with_output().unwrap();
    let view: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(view["state"], "Disconnected");
    assert_eq!(view["rows"], serde_json::json!([]));
    assert!(view["message"].as_str().unwrap().contains("profiles"));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap().trim(),
        "Invalid menu request. Reopen Moth."
    );
    assert!(!f.0.join("run/control.sock").exists());
}

#[test]
fn active_daemon_crash_releases_only_its_proxy() {
    crash_at("owner-loss");
}

#[test]
fn daemon_crash_during_validation_reaps_the_validator() {
    crash_at("owner-loss-validation");
}

#[test]
fn daemon_crash_during_drain_still_reaps_an_unresponsive_child() {
    crash_at("owner-loss-drain");
}

#[test]
fn daemon_crash_releases_serving_and_staged_proxy_owners() {
    crash_at("owner-loss-switch");
    crash_at("owner-loss-ping");
}

fn crash_at(mode: &str) {
    let f = Fixture::new();
    let decoy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = new_port();
    let mut client = start_session(&f, &f.config(port), mode, false);
    if mode == "owner-loss-validation" {
        wait_for(&f.0.join("validating"));
    } else {
        assert!(wait(&mut client).success());
        assert_eq!(f.status()["phase"], "connected");
        if matches!(mode, "owner-loss-switch" | "owner-loss-ping") {
            let store = moth_profiles::catalog::Store::open(f.0.join("catalog")).unwrap();
            let path = toml::Value::String(f.0.join("input.json").to_str().unwrap().into());
            let document =
                format!("[profiles.fixture]\nfile={path}\n[profiles.second]\nfile={path}\n");
            store.save(&store.named().unwrap(), &document).unwrap();
            fs::write(f.0.join("mode"), "owner-loss-candidate").unwrap();
            let operation = if mode == "owner-loss-switch" {
                "up"
            } else {
                "ping"
            };
            client = f
                .command()
                .args([operation, "second"])
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            wait_for(&f.0.join("validating"));
            assert_eq!(f.status()["name"], "fixture");
        }
        if mode == "owner-loss-drain" {
            client = f
                .command()
                .arg("down")
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            wait_for(&f.0.join("draining"));
        }
    }
    let socket = f.0.join("run/control.sock");
    let mut leases = vec![fs::File::open(f.0.join("engine.lease")).unwrap()];
    if matches!(mode, "owner-loss-switch" | "owner-loss-ping") {
        leases.push(fs::File::open(f.0.join("candidate.lease")).unwrap());
    }
    for lease in &leases {
        assert!(matches!(
            lease.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
    }
    f.signal_daemon("-KILL").unwrap();
    assert_eq!(wait(&mut client).success(), mode == "owner-loss");
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut released = false;
    while Instant::now() < deadline {
        if TcpListener::bind(("127.0.0.1", port)).is_ok()
            && !fs::read_dir(&f.0)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("moth-config-"))
            && leases.iter().all(|lease| lease.try_lock().is_ok())
        {
            released = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let status = f.command().args(["status", "--json"]).output().unwrap();
    assert!(!status.status.success() && status.stdout.is_empty());
    assert!(std::net::TcpStream::connect(decoy.local_addr().unwrap()).is_ok());
    // This test owns the private runtime. The client must preserve the refused socket.
    fs::remove_file(socket).unwrap();
    assert!(
        released,
        "proxy listener or private snapshot survived daemon loss"
    );
}

#[test]
fn cleanup_preserves_a_replaced_snapshot_until_explicit_retry() {
    let f = Fixture::new();
    let mut up = start_session(&f, &http_config(&f, new_port()), "http-pause", false);
    wait_for(&f.0.join("probe-started"));
    let path = fs::read_dir(&f.0)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("moth-config-"))
        .unwrap()
        .path();
    let other = f.0.join("unrelated");
    fs::write(&other, "independent").unwrap();
    fs::rename(other, &path).unwrap();
    let result = f.command().arg("down").output().unwrap();
    assert!(!wait(&mut up).success());
    assert_eq!(
        fs::read_to_string(&path).as_deref().ok(),
        Some("independent")
    );
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(f.status()["cleanup_failed"], true);
    fs::remove_file(path).unwrap();
    assert!(f.command().arg("down").output().unwrap().status.success());
    assert_eq!(f.status()["outstanding"], serde_json::json!([]));
    assert!(f.stop_daemon("-TERM"));
}

#[test]
#[cfg(target_os = "macos")]
fn proxy_worker_loss_releases_each_stage() {
    for mode in ["owner-loss-validation", "owner-loss", "owner-loss-drain"] {
        let f = Fixture::new();
        let port = new_port();
        let mut up = start_session(&f, &f.config(port), mode, false);
        if mode == "owner-loss-validation" {
            wait_for(&f.0.join("validating"));
        } else {
            assert!(wait(&mut up).success());
        }
        let mut drain =
            (mode == "owner-loss-drain").then(|| f.command().arg("down").spawn().unwrap());
        if drain.is_some() {
            wait_for(&f.0.join("draining"));
        }
        let lease = fs::File::open(f.0.join("engine.lease")).unwrap();
        assert!(matches!(
            lease.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        let pid = fs::read_to_string(f.0.join("worker.pid")).unwrap();
        let worker = Command::new("/bin/ps")
            .args(["-p", &pid, "-o", "command="])
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&worker.stdout).contains("__proxy-worker"));
        assert!(
            Command::new("/bin/kill")
                .args(["-KILL", &pid])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(wait(&mut up).success(), mode != "owner-loss-validation");
        if let Some(ref mut child) = drain {
            assert!(wait(child).success());
        }
        assert!(f.command().arg("down").output().unwrap().status.success());
        lease.try_lock().unwrap();
        TcpListener::bind(("127.0.0.1", port)).unwrap();
        assert!(
            !fs::read_dir(&f.0)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("moth-config-"))
        );
        fs::write(f.0.join("mode"), "normal").unwrap();
        assert!(
            f.command()
                .args(["up", "fixture"])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(f.stop_daemon("-TERM"));
    }
}
