use std::process::Command;

#[test]
fn edit_requires_terminal_before_loading_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_moth"))
        .arg("edit")
        .env("MOTH_CATALOG_DIR", temp.path().join("absent"))
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("terminal"));
    assert!(!temp.path().join("absent").exists());
}

#[test]
fn external_editor_manages_named_profiles_in_a_terminal() {
    let status = Command::new("python3")
        .args([
            "tests/fixtures/edit_profiles.py",
            env!("CARGO_BIN_EXE_moth"),
        ])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn dashboard_disconnects_during_startup_and_switch_preflight() {
    let result = Command::new("python3")
        .args([
            "tests/fixtures/verification_workflow.py",
            env!("CARGO_BIN_EXE_moth"),
            "--pending",
        ])
        .status()
        .unwrap();
    assert!(result.success());
}

#[test]
fn inline_selection_preserves_shell_and_revalidates_profiles() {
    let result = Command::new("python3")
        .args([
            "tests/fixtures/verification_workflow.py",
            env!("CARGO_BIN_EXE_moth"),
            "--inline",
        ])
        .status()
        .unwrap();
    assert!(result.success());
}
