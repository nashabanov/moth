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
