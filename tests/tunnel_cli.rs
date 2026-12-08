#![cfg(target_os = "macos")]

use moth_profiles::catalog::Store;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture {
    root: tempfile::TempDir,
    cli: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let cli = root.path().join("moth");
        fs::copy(env!("CARGO_BIN_EXE_moth"), &cli).unwrap();
        let store = Store::open(root.path().join("catalog")).unwrap();
        store.save(&store.named().unwrap(),
            "[profiles.lab]\nurl='trojan://fixture-secret@example.invalid:443?security=tls&type=tcp'").unwrap();
        Self { root, cli }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(&self.cli)
            .args(args)
            .current_dir(self.root.path())
            .env("MOTH_CATALOG_DIR", self.root.path().join("catalog"))
            .env("MOTH_RUNTIME_DIR", self.root.path().join("run"))
            .output()
            .unwrap()
    }

    fn companion(&self, verb: &str, code: u8) {
        let file = self.root.path().join("moth-tunnel-helper");
        fs::write(&file, format!("#!/bin/sh\necho fixture-secret >&2\n[ \"$#\" = 1 ] && [ \"$1\" = '{verb}' ] || exit 99\nexit {code}\n")).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
    }
}

fn rejected(output: Output, guidance: &str, code: i32) {
    assert_eq!(output.status.code(), Some(code));
    assert!(output.stdout.is_empty());
    let reason = String::from_utf8(output.stderr).unwrap();
    assert!(!reason.contains("fixture-secret"));
    assert!(reason.contains(guidance), "{reason}");
}

#[test]
fn administrative_commands_reject_unpinned_package_before_authorization() {
    let fixture = Fixture::new();
    for (command, verb) in [("setup", "setup-v1"), ("uninstall", "uninstall-v1")] {
        fixture.companion(verb, 77);
        rejected(fixture.run(&["tunnel", command]), "package digest", 1);
    }
    assert!(!fixture.root.path().join("run").exists());
}

#[test]
fn corrupt_pin_fails_before_helper_lookup() {
    let fixture = Fixture::new();
    let file = fixture.root.path().join("catalog/profiles-v1.toml");
    let snapshot = fs::read_to_string(&file).unwrap();
    assert!(snapshot.contains("revision = 1"));
    fs::write(file, snapshot.replace("revision = 1", "revision = 0")).unwrap();
    rejected(fixture.run(&["tunnel", "up", "lab"]), "catalog", 1);
    rejected(fixture.run(&["up", "lab"]), "catalog", 1);
}

#[tokio::test]
async fn tunnel_commands_preserve_a_serving_proxy() {
    use moth_core::lifecycle::{Phase, Snapshot};
    use moth_transport::{ipc::Request, server};
    use std::{os::unix::fs::DirBuilderExt, time::Duration};

    let fixture = Fixture::new();
    let dir = fixture.root.path().join("run");
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("control.sock");
    let listener = tokio::net::UnixListener::bind(&path).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    for args in [
        &["tunnel", "up", "lab"][..],
        &["tunnel", "down"],
        &["up", "lab"],
    ] {
        let proxy = args[0] == "up";
        let inspect = async {
            let (stream, _) = listener.accept().await.unwrap();
            server::serve_request(stream, async |request| {
                if proxy {
                    assert!(matches!(request, Request::Activate(input) if input.profile.is_some() && input.name.as_deref() == Some("lab")));
                } else {
                    assert!(matches!(request, Request::Status));
                }
                Ok(Snapshot {
                    phase: Phase::Connected,
                    ..Snapshot::default()
                }
                .into())
            })
            .await;
        };
        let cli = tokio::process::Command::new(&fixture.cli)
            .args(args)
            .env("MOTH_CATALOG_DIR", fixture.root.path().join("catalog"))
            .env("MOTH_RUNTIME_DIR", &dir)
            .kill_on_drop(true)
            .output();
        let (output, ()) =
            tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(cli, inspect) })
                .await
                .unwrap();
        let output = output.unwrap();
        if proxy {
            assert!(output.status.success());
        } else {
            rejected(output, "moth down", 1);
        }
    }
}

#[test]
fn tunnel_usage_errors_point_to_tunnel_help() {
    let fixture = Fixture::new();
    rejected(
        fixture.run(&["tunnel", "up", "lab", "fixture-secret"]),
        "moth tunnel --help",
        2,
    );
}
