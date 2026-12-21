use super::*;
use moth_core::{controller::Controller, observations::Protocol};
use serde_json::json;
use tokio::{net::TcpListener, sync::oneshot};

const WAIT: Duration = Duration::from_secs(5);
const ENGINE: &str = r#"#!/usr/bin/python3
import json
import socket
import sys
import time
from pathlib import Path

if sys.argv[1:] == ["version"]:
    print("Xray 26.11.9")
    sys.exit(0)

snapshot = Path(sys.argv[-1])
config = json.loads(snapshot.read_bytes())
if sys.argv[1:-1] == ["run", "-test", "-config"]:
    Path("validated").write_text(str(snapshot))
    sys.exit(0)

assert sys.argv[1:-1] == ["run", "-config"]
assert snapshot == Path(Path("validated").read_text())
Path("launched").touch()
inbound = config["inbounds"][0]
with socket.socket() as listener:
    listener.bind((inbound["listen"], inbound["port"]))
    listener.listen()
    if inbound["protocol"] == "http":
        # A TCP handshake may complete while the engine is still starting its accept loop.
        time.sleep(0.5)
    probe, _ = listener.accept()
    with probe:
        with probe.makefile("rb") as request:
            if inbound["protocol"] == "socks":
                assert request.read(3) == b"\x05\x01\x00"
            else:
                assert request.readline() == b"OPTIONS * HTTP/1.1\r\n"
                assert request.readline() == b"Host: localhost\r\n"
                assert request.readline() == b"\r\n"
        Path("challenged").touch()
        while not Path("reply").exists():
            time.sleep(0.01)
        if inbound["protocol"] == "socks":
            probe.sendall(b"\x05\x00")
            probe.recv(1)
        else:
            probe.sendall(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\nProxy-Connection: close\r\n\r\n")
    while True:
        time.sleep(1)
"#;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let directory =
                std::env::temp_dir().join(format!("moth-xray-fixture-{}-{id}", std::process::id()));
            match std::fs::create_dir(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("fixture directory: {error}"),
            }
        };
        let fixture = Self(directory);
        let exe = fixture.0.join("xray");
        std::fs::write(&exe, ENGINE).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        fixture
    }

    fn runner(
        &self,
        port: u16,
        protocol: &str,
    ) -> (
        Controller,
        Input,
        oneshot::Receiver<()>,
        oneshot::Sender<()>,
    ) {
        let bytes = serde_json::to_vec(&json!({
            "inbounds": [{"protocol": protocol, "listen": "127.0.0.1", "port": port}],
            "outbounds": [{
                "protocol": "vless",
                "settings": {"address": "example.invalid", "port": 443, "id": "fixture"}
            }]
        }))
        .unwrap();
        let input = Input::new(bytes, self.0.clone());
        let (ack, preflighted) = oneshot::channel();
        let (allow, permission) = oneshot::channel();
        let mut gate = Some((ack, permission));
        let exe = self.0.join("xray");
        let controller = Controller::with_runner(move |input, effects| {
            let exe = exe.clone();
            run_with_executable(input, effects, gate.take(), move || Ok(exe))
        });
        (controller, input, preflighted, allow)
    }

    fn validated_snapshot(&self, bytes: &[u8]) -> PathBuf {
        assert!(!self.0.join("launched").exists());
        let path = PathBuf::from(std::fs::read_to_string(self.0.join("validated")).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn gated_preflight_cancel_releases_the_unlaunched_snapshot() {
    let fixture = Fixture::new();
    let (controller, input, preflighted, allow) = fixture.runner(1080, "socks");
    let bytes = input.bytes.clone();
    let up = controller.start(input);
    timeout(WAIT, preflighted).await.unwrap().unwrap();
    let snapshot = fixture.validated_snapshot(&bytes);
    assert_eq!(controller.status().phase, Phase::Connecting);
    let down = timeout(WAIT, controller.stop())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(down.phase, Phase::Disconnected);
    assert!(down.owned.is_empty());
    assert_eq!(up.await.unwrap(), Err(Fault::Cancelled));
    assert!(allow.send(()).is_err());
    assert!(!snapshot.exists());
    assert!(!fixture.0.join("launched").exists());
}

#[tokio::test]
async fn gated_owned_readiness_waits_for_the_expected_protocol_response() {
    for (inbound, protocol) in [("socks", Protocol::Socks5), ("http", Protocol::Http)] {
        let fixture = Fixture::new();
        // Reserve the port without creating a listener the occupancy probe could reach.
        let reservation = tokio::net::TcpSocket::new_v4().unwrap();
        reservation.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let (controller, input, preflighted, allow) =
            fixture.runner(reservation.local_addr().unwrap().port(), inbound);
        let bytes = input.bytes.clone();
        let mut up = controller.start(input);
        timeout(WAIT, preflighted).await.unwrap().unwrap();
        let snapshot = fixture.validated_snapshot(&bytes);
        drop(reservation);
        allow.send(()).unwrap();
        tokio::select! {
            result = &mut up => panic!("{inbound} startup finished before the challenge: {result:?}"),
            result = timeout(WAIT, async {
                while !fixture.0.join("challenged").exists() {
                    sleep(Duration::from_millis(10)).await;
                }
            }) => assert!(result.is_ok(), "{inbound} challenge timed out, launched={}",
                          fixture.0.join("launched").exists()),
        }
        assert_eq!(controller.status().phase, Phase::Connecting);
        std::fs::write(fixture.0.join("reply"), []).unwrap();
        let ready = timeout(WAIT, up).await.unwrap().unwrap().unwrap();
        assert_eq!(ready.phase, Phase::Connected);
        assert!(!snapshot.exists(), "ready engine still has a named config");
        assert!(!ready.owned.contains(&Resource::Snapshot));
        assert_eq!(ready.observations.protocol, Some(protocol));
        assert!(ready.observations.check.is_none());
        let down = timeout(WAIT, controller.stop())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(down.owned.is_empty());
        assert!(!snapshot.exists());
    }
}

#[tokio::test]
async fn gated_launch_rejects_a_foreign_listener_and_leaves_it_serving() {
    let fixture = Fixture::new();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (controller, input, preflighted, allow) = fixture.runner(address.port(), "socks");
    let bytes = input.bytes.clone();
    let up = controller.start(input);
    timeout(WAIT, preflighted).await.unwrap().unwrap();
    let snapshot = fixture.validated_snapshot(&bytes);
    allow.send(()).unwrap();
    assert_eq!(
        timeout(WAIT, up).await.unwrap().unwrap(),
        Err(Fault::ProxyPortOccupied)
    );
    let down = timeout(WAIT, controller.stop())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(down.owned.is_empty());
    assert!(!snapshot.exists());
    assert!(!fixture.0.join("launched").exists());

    // The occupancy probe left a queued connection; drain it before testing a fresh exchange.
    let (mut probe, _) = timeout(WAIT, listener.accept()).await.unwrap().unwrap();
    assert_eq!(
        timeout(WAIT, probe.read(&mut [0])).await.unwrap().unwrap(),
        0
    );
    let mut client = TcpStream::connect(address).await.unwrap();
    let (mut accepted, _) = timeout(WAIT, listener.accept()).await.unwrap().unwrap();
    accepted.write_all(b"foreign").await.unwrap();
    let mut response = [0; 7];
    timeout(WAIT, client.read_exact(&mut response))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&response, b"foreign");
}

#[tokio::test]
async fn ownership_requires_both_listener_and_accepted_socket_records() {
    let endpoint: SocketAddr = "127.0.0.1:1080".parse().unwrap();
    let local: SocketAddr = "127.0.0.1:12345".parse().unwrap();
    let (results, observed) = oneshot::channel();
    let mut results = Some(results);
    let controller = Controller::with_runner(move |_, effects| {
        let results = results.take().unwrap();
        async move {
            let mut session = Session {
                stderr: None,
                effects,
                directory: "/".into(),
                file: None,
                helper: None,
                helper_kind: Resource::Helper,
                child: None,
            };
            let listener = format!("f1\nn{endpoint}\nTST=LISTEN\n");
            let accepted = format!("f2\nn{endpoint}->{local}\nTST=ESTABLISHED\n");
            let mut outcomes = Vec::new();
            for records in [&listener, &accepted, &format!("{listener}{accepted}")] {
                let mut command = session.command(Path::new("/usr/bin/printf"));
                command.args(["%s", records]);
                outcomes.push(
                    session
                        .inspect_ownership(command, endpoint, local, Instant::now() + WAIT)
                        .await,
                );
            }
            results.send(outcomes).unwrap();
            session.cleanup().await.unwrap();
        }
    });
    let _up = controller.start(Input::new(vec![], "/".into()));
    assert_eq!(
        timeout(WAIT, observed).await.unwrap().unwrap(),
        [Ok(false), Err(Fault::EndpointConflict), Ok(true)]
    );
}
