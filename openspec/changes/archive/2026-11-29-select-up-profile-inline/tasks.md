## 1. Inline interaction

- [x] 1.1 Start with a failing pseudo-terminal test for unnamed up that places a sentinel above the command and checks that it survives without alternate-screen entry or a full-screen clear. Route the command to an inline prompt and verify the test passes.
- [x] 1.2 Drive filtering, no matches, empty catalog, navigation, active markers and explicit confirmation with deterministic tests. Reuse Selection and verify a single saved row still requires confirmation.
- [x] 1.3 Test cancellation, signal interruption, I/O failure and resize during selection. Verify the terminal modes and cursor are restored and no activation is submitted on cancellation or error.

## 2. Activation and command compatibility

- [x] 2.1 Test an edit, deletion and same-name replacement before Enter. Revalidate the displayed ProfileRef on confirmation and verify each mismatch requests a fresh selection.
- [x] 2.2 Extend the existing verification_workflow.py pseudo-terminal fixture to verify switching from an active profile through the inline prompt, separation of prompts from the successful result, and the verified endpoint. Exercise named up, bare moth, unnamed ping and redirected streams through their existing entry points.
- [x] 2.3 Update command help and the README with inline controls, cancellation and the named form for scripts. Check the documented flow against the pseudo-terminal fixture.

## 3. Workspace verification

- [x] 3.1 Run cargo fmt --check, cargo build --locked and cargo test --locked and verify all pass.
