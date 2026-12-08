#![cfg(target_os = "macos")]

use std::process::Command;

#[test]
fn package_companion_cannot_request_elevation() {
    for verb in ["setup-v1", "uninstall-v1"] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth-tunnel-helper"))
            .arg(verb)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn management_refuses_an_unenrolled_non_root_caller() {
    let output = Command::new(env!("CARGO_BIN_EXE_moth-tunnel-helper"))
        .args(["install-protected-v1", "501"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(77));
}
