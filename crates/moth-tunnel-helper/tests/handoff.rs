#![cfg(target_os = "macos")]

use std::process::Command;

#[test]
fn authenticated_handoff_precedes_acquisition_and_isolates_exec() {
    let directory = tempfile::tempdir().unwrap();
    let test = directory.path().join("handoff-test");
    let build = Command::new("cc")
        .args([
            "-std=c11",
            "-D_DARWIN_C_SOURCE",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Isrc/macos",
            "src/macos/handoff.c",
            "tests/handoff.c",
            "-o",
        ])
        .arg(&test)
        .status()
        .unwrap();
    assert!(build.success());
    assert!(Command::new(test).status().unwrap().success());
}
