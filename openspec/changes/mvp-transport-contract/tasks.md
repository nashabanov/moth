# Tasks

## 1. Verify versioned exchange

- [ ] 1.1 Run the fixed-frame and compatibility tests in ipc.rs and client.rs. Close coverage gaps for v2 profile up and switch by checking the encoded header, pinned revision, working directory and exact body against a synthetic fixture. Verify v1 raw commands and v3 observations against design.md.
- [ ] 1.2 Exercise nil profile IDs, revision zero, oversized bodies and headers, truncated requests and wrong version/command pairs. Verify each is rejected before dispatch. Keep sanitized wire errors and test any demonstrated defect red before correcting it within the crate.
- [ ] 1.3 Exercise a socket peer closing after it reads one complete switch or check. Assert OutcomeUnknown and one submission. Exercise observe under the same conditions and assert Unavailable. Confirm an explicit legacy protocol rejection returns InvalidFrame.

## 2. Hand off to integration

- [ ] 2.1 Run `cargo test --locked -p moth-transport` including endpoint ownership tests. Give the integration owner the branch revision, version matrix, passing test names and any cross-crate mismatch with a reproducer.
