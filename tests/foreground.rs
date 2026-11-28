use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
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
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn config(&self, port: u16) -> PathBuf {
        let path = self.0.join("input.json");
        fs::write(&path,format!(r#"{{"inbounds":[{{"listen":"127.0.0.1","port":{port},"protocol":"socks","settings":{{"auth":"noauth","udp":false}}}}],"outbounds":[{{"protocol":"trojan","settings":{{"servers":[{{"address":"127.0.0.1","port":443,"password":"fixture-secret"}}]}}}}]}}"#)).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn foreground(f: &Fixture, path: &Path, mode: &str, real: bool) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_moth"));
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
            panic!("foreground timed out");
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
    let path = f.config(port);
    if mode == "vless" {
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        json["outbounds"][0] = serde_json::json!({"protocol":"vless","settings":{"vnext":[{"address":"127.0.0.1","port":443,"users":[{"id":"f39b56aa-a622-4a84-8ef0-05d857928227","encryption":"none"}]}]}});
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    }
    let mut child = foreground(&f, &path, mode, real);
    let lines = BufReader::new(child.stdout.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in lines.lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    loop {
        let line = rx
            .recv_timeout(Duration::from_secs(15))
            .expect("readiness not observed");
        if line.starts_with("Connected ") {
            break;
        }
    }
    assert!(
        Command::new("/bin/kill")
            .args([signal, &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(wait(&mut child).success());
    let phases: Vec<_> = rx.iter().collect();
    assert!(phases.iter().any(|line| line.starts_with("Disconnecting ")));
    assert!(phases.iter().any(|line| line.starts_with("Disconnected ")));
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
    let path = f.config(listener.local_addr().unwrap().port());
    let endpoint = listener.local_addr().unwrap();
    drop(listener);
    if mode == "foreign" {
        let root = f.0.clone();
        std::thread::spawn(move || {
            // Start the foreign service only after the validation helper runs.
            let deadline = Instant::now() + Duration::from_secs(5);
            while !root.join("validating").exists() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            let foreign = TcpListener::bind(endpoint).unwrap();
            fs::write(root.join("occupied"), b"").unwrap();
            if let Ok((mut stream, _)) = foreign.accept() {
                stream.write_all(&[5, 0]).unwrap();
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }
    let mut child = foreground(&f, &path, mode, false);
    assert!(!wait(&mut child).success());
    let output = child.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(text.contains(stage), "{text}");
    assert!(!text.contains("fixture-secret"));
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
    failure("foreign", "EndpointConflict");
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
