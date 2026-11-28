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
