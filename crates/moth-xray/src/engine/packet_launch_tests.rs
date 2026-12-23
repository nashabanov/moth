use super::*;
use std::{io::Read, os::unix::net::UnixStream};

#[tokio::test]
async fn only_packet_process_receives_the_connected_descriptor() {
    let (mut owner, tunnel) = UnixStream::pair().unwrap();
    owner
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut unrelated = Command::new("/bin/sleep");
    unrelated.arg("10").kill_on_drop(true);
    let mut sibling = unrelated.spawn().unwrap();
    let mut packet = Command::new("/bin/sh");
    packet
        .env_clear()
        .arg("-c")
        .arg(r#"test "$XRAY_TUN_FD" = 0 && printf x >&0"#);
    let mut child = spawn_packet_process(packet, Some(tunnel.into())).unwrap();
    let status = timeout(Duration::from_secs(2), child.wait())
        .await
        .unwrap()
        .unwrap();
    let mut receipt = Vec::new();
    owner.read_to_end(&mut receipt).unwrap();
    sibling.kill().await.unwrap();
    assert!(status.success());
    assert_eq!(receipt, b"x");
}

#[test]
fn cancelled_children_are_reaped_without_parent_fd_growth() {
    // Count only this contract's descriptors, independently of other tests.
    const MARKER: &str = "MOTH_ISOLATED_PACKET_TEST";
    if std::env::var_os(MARKER).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "engine::packet_launch_tests::cancelled_children_are_reaped_without_parent_fd_growth"])
            .env(MARKER, "1")
            .status().unwrap();
        assert!(status.success());
        return;
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let count = || std::fs::read_dir("/dev/fd").unwrap().count();
        // Initialize Tokio's process signal driver before taking the baseline.
        assert!(
            Command::new("/usr/bin/true")
                .status()
                .await
                .unwrap()
                .success()
        );
        let baseline = count();
        for _ in 0..8 {
            let (mut owner, tunnel) = UnixStream::pair().unwrap();
            owner
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            // Run the two preflight command shapes while the tunnel is open.
            for args in [vec!["version"], vec!["run", "-test", "-config", "fixture"]] {
                let mut probe = engine_command(Path::new("/"), Path::new("/bin/sh"));
                probe
                    .arg("-c")
                    .arg(r#"test -z "${XRAY_TUN_FD+x}" && test ! -S /dev/fd/0"#)
                    .arg("fixture")
                    .args(args);
                assert!(probe.status().await.unwrap().success());
            }
            let mut packet = Command::new("/bin/sleep");
            packet.arg("10").kill_on_drop(true);
            let gate = std::sync::Arc::new(std::sync::Barrier::new(2));
            let other_gate = gate.clone();
            let unrelated = std::thread::spawn(move || {
                other_gate.wait();
                std::process::Command::new("/bin/sleep")
                    .arg("10")
                    .spawn()
                    .unwrap()
            });
            gate.wait();
            let mut child = spawn_packet_process(packet, Some(tunnel.into())).unwrap();
            let mut sibling = unrelated.join().unwrap();
            terminate(&mut child).await.unwrap();
            assert!(child.try_wait().unwrap().is_some());
            assert_eq!(owner.read(&mut [0]).unwrap(), 0);
            sibling.kill().unwrap();
            sibling.wait().unwrap();
            drop(sibling);
            drop(owner);
            drop(child);
            assert_eq!(count(), baseline);
            let (mut owner, tunnel) = UnixStream::pair().unwrap();
            owner
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let missing = Command::new("/dev/null/moth-fixture");
            assert!(spawn_packet_process(missing, Some(tunnel.into())).is_err());
            assert_eq!(owner.read(&mut [0]).unwrap(), 0);
            drop(owner);
            assert_eq!(count(), baseline);
        }
    });
}

#[test]
fn tunnel_dns_socket_is_private_and_reachable_under_daemon_umask() {
    const MARKER: &str = "MOTH_ISOLATED_DNS_UMASK";
    if std::env::var_os(MARKER).is_none() {
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", r#"umask 0177 && exec "$@" "#, "dns-probe"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "engine::packet_launch_tests::tunnel_dns_socket_is_private_and_reachable_under_daemon_umask"])
            .env(MARKER, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = tunnel_probe_directory().unwrap();
    let path = dir.path().join("dns");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert_eq!(dir.path().metadata().unwrap().mode() & 0o777, 0o700);
    let client = UnixStream::connect(&path).unwrap();
    drop((client, listener));
    dir.close().unwrap();
    assert!(!path.parent().unwrap().exists());
}
