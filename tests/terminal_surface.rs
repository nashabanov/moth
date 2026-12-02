use std::process::Command;
#[test]
fn public_help_and_pipes_match_the_named_contract() {
    let dir = tempfile::tempdir().unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", dir.path().join("catalog"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .args(args)
            .output()
            .unwrap()
    };
    let help = String::from_utf8(cli(&["--help"]).stdout).unwrap();
    for name in ["edit", "up", "down", "status", "ping", "logs"] {
        assert!(
            help.lines()
                .any(|l| l.trim_start().starts_with(&format!("{name} "))),
            "{help}"
        );
    }
    for obsolete in [
        "switch",
        "observe",
        "check",
        "tui",
        "subscription",
        "profile",
    ] {
        assert!(
            !help
                .lines()
                .any(|l| l.trim_start().starts_with(&format!("{obsolete} "))),
            "{help}"
        );
        assert_eq!(cli(&[obsolete]).status.code(), Some(2));
    }
    for args in [
        vec!["up", "--pick"],
        vec!["up", "--config", "private-path"],
        vec!["ping", "--method", "tcp"],
        vec!["up", "--profile", "old-id"],
        vec!["--settings", "private-path"],
        vec!["ping", "--all"],
    ] {
        let result = cli(&args);
        assert_eq!(result.status.code(), Some(2));
        assert!(
            result.stdout.is_empty()
                && !String::from_utf8_lossy(&result.stderr).contains("private-path")
        );
    }
    for args in [vec![], vec!["up"], vec!["ping"], vec!["edit"]] {
        let out = cli(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    assert!(!dir.path().join("catalog").exists());
    assert!(!dir.path().join("run").exists());
    assert!(cli(&["--version"]).status.success());
}

#[test]
fn failed_name_lookup_never_turns_unrecognized_input_into_log_content() {
    let dir = tempfile::tempdir().unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", dir.path().join("profiles"))
            .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
            .args(args)
            .output()
            .unwrap()
    };
    let result = invoke(&["up", "accidentally-pasted-secret"]);
    assert_eq!(result.status.code(), Some(1));
    let logs = invoke(&["logs"]);
    let guidance = "Unknown saved profile. Check the name in moth edit.";
    assert!(String::from_utf8_lossy(&result.stderr).contains(guidance));
    assert!(String::from_utf8_lossy(&logs.stdout).contains(guidance));
    for bytes in [result.stdout, result.stderr, logs.stdout, logs.stderr] {
        assert!(!String::from_utf8_lossy(&bytes).contains("accidentally-pasted-secret"));
    }
}

#[test]
fn unreadable_catalog_attempt_records_the_failed_lookup_stage() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = tempfile::tempdir().unwrap();
    let store = moth_profiles::catalog::Store::open(dir.path().join("catalog")).unwrap();
    let path = store.path().join("profiles-v1.toml");
    fs::write(&path, "untrusted-fixture-secret").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    for (args, success) in [(vec!["up", "private-fixture"], false), (vec!["logs"], true)] {
        let out = Command::new(env!("CARGO_BIN_EXE_moth"))
            .env("MOTH_CATALOG_DIR", store.path())
            .args(args)
            .output()
            .unwrap();
        let message = if success { out.stdout } else { out.stderr };
        let message = String::from_utf8(message).unwrap();
        assert_eq!(out.status.success(), success);
        assert!(
            message.contains("Cannot read the saved profiles")
                && message.contains("private Moth directory"),
            "{message}"
        );
        assert!(
            !message.contains("private-fixture") && !message.contains("untrusted-fixture-secret")
        );
    }
}

#[test]
#[cfg(target_os = "macos")]
fn tunnel_up_rejects_unknown_pins_before_contacting_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_moth"))
        .env("MOTH_CATALOG_DIR", dir.path().join("profiles"))
        .env("MOTH_RUNTIME_DIR", dir.path().join("run"))
        .args(["tunnel", "up", "accidentally-pasted-secret"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let message = String::from_utf8(result.stderr).unwrap();
    assert!(message.contains("Unknown saved profile"), "{message}");
    assert!(!message.contains("accidentally-pasted-secret"));
    assert!(!dir.path().join("run").exists());
}
