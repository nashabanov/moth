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
    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_moth"));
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
        .args(["up", "--config"])
        .arg(path)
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
    assert!(text.contains(stage), "{text}");
    assert!(!text.contains("fixture-secret"));
    assert!(!text.contains(f.0.to_str().unwrap()));
}
#[test]
fn unsupported_version() {
    failure("unsupported", "UnsupportedVersion");
}
#[test]
fn validation_timeout() {
    failure("stall", "Validation");
}
#[test]
fn sanitized_validation_failure() {
    failure("invalid", "Validation");
}
#[test]
fn foreign_listener() {
    failure("foreign", "ProxyPortOccupied");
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
    failure("reject", "Readiness");
}
#[test]
fn early_exit() {
    failure("exit", "Exited");
}
#[test]
fn launch_uses_validated_snapshot_and_resolved_executable() {
    ready_then_signal(false, "-TERM", "snapshot");
}

#[test]
fn missing_engine() {
    failure("missing", "MissingBinary");
}
#[test]
fn exit_during_negotiation() {
    failure("exit-probe", "Exited");
}

#[test]
fn exit_during_http_negotiation() {
    failure("http-exit-probe", "Exited");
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
        .args(["up", "--config", "input.json"])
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
    let path = f.config(new_port());
    let mut up = start_session(&f, &path, "delay", false);
    assert!(wait(&mut up).success());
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
    f.signal_daemon("-TERM").unwrap();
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
    assert!(human.starts_with("Failed\n"));
    assert!(human.contains("Retry moth down"));
    assert!(
        human
            .lines()
            .any(|line| line.starts_with("Outstanding") && line.contains("private config copy")),
        "{human}"
    );
    assert!(!human.contains(snapshot.to_str().unwrap()));
    let rejected = f
        .command()
        .args(["up", "--config"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    fs::remove_dir(snapshot).unwrap();
    let retry = f.command().arg("down").output().unwrap();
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
        .args(["up", "--config"])
        .arg(path)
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
    let (mut peer, _) = listener.accept().unwrap();
    let mut length = [0; 4];
    peer.read_exact(&mut length).unwrap();
    let mut header = vec![0; u32::from_be_bytes(length) as usize];
    peer.read_exact(&mut header).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&header).unwrap()["command"],
        "down"
    );
    drop(peer);
    assert!(!wait(&mut client).success());
    let output = client.wait_with_output().unwrap();
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("after submission"));
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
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

#[test]
fn profile_bootstrap_and_switch_keep_generation_identity() {
    let f = Fixture::new();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = f.config(port);
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/xray.py"),
        f.0.join("xray"),
    )
    .unwrap();
    fs::write(f.0.join("mode"), "normal").unwrap();
    let cli = |args: &[&str]| {
        f.command()
            .env("PATH", &f.0)
            .env("TMPDIR", &f.0)
            .env("MOTH_CATALOG_DIR", f.0.join("catalog"))
            .args(args)
            .output()
            .unwrap()
    };
    let add = || {
        String::from_utf8(
            cli(&[
                "profile",
                "add",
                "--config",
                config.to_str().unwrap(),
                "--name",
                "Lab",
            ])
            .stdout,
        )
        .unwrap()
        .trim()
        .to_owned()
    };
    let a = add();
    let b = add();
    let up = cli(&["up", "--profile", &a]);
    assert!(up.status.success());
    assert!(up.stderr.is_empty());
    let summary = String::from_utf8(up.stdout).unwrap();
    assert!(summary.starts_with("Connected · Lab\n"));
    assert!(summary.contains(&format!("Profile ID       {a}")));
    assert!(summary.contains("Local proxy      Ready"));
    let old = f.status();
    assert_eq!(old["profile"]["id"], a);
    let missing_catalog = f.0.join("missing-catalog");
    let human = f
        .command()
        .env("MOTH_CATALOG_DIR", &missing_catalog)
        .arg("status")
        .output()
        .unwrap();
    assert!(human.status.success());
    assert!(human.stderr.is_empty());
    assert!(
        String::from_utf8(human.stdout)
            .unwrap()
            .starts_with(&format!("Connected · {a}\n"))
    );
    assert!(!missing_catalog.exists());
    assert!(cli(&["up", "--profile", &a]).status.success());
    assert_eq!(f.status(), old);
    assert!(cli(&["switch", "--profile", &a]).status.success());
    assert_eq!(f.status()["generation"], old["generation"]);
    fs::write(f.0.join("mode"), "unsupported").unwrap();
    assert!(!cli(&["switch", "--profile", &b]).status.success());
    assert_eq!(f.status(), old);
    fs::write(f.0.join("mode"), "normal").unwrap();
    assert!(cli(&["switch", "--profile", &b]).status.success());
    assert_eq!(f.status()["profile"]["id"], b);
    assert_ne!(f.status()["generation"], old["generation"]);
    assert!(cli(&["profile", "remove", &b]).status.success());
    assert_eq!(f.status()["profile"]["id"], b);
    let status = cli(&["status"]);
    assert!(status.status.success());
    assert!(status.stderr.is_empty());
    let status = String::from_utf8(status.stdout).unwrap();
    assert!(
        status.starts_with(&format!("Connected · {b}\n")),
        "{status:?}"
    );
    let down = cli(&["down"]);
    assert!(down.status.success());
    assert!(down.stderr.is_empty());
    assert_eq!(down.stdout, b"Disconnected\n");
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
                "Cancelled"
            } else {
                "ReadinessRejected"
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
            .contains("ProxyPortOccupied")
    );
    assert!(!f.0.join("launches").exists());
    assert!(std::net::TcpStream::connect(listener.local_addr().unwrap()).is_ok());
    let status = f.status();
    assert_eq!(status["version"], 1);
    assert_eq!(status["failure"], "endpoint_conflict");
    assert_eq!(status["fault_detail"], "proxy_port_occupied");
}
