# Tasks

## 1. Verify versioned exchange

- [x] 1.1 Run the fixed-frame and compatibility tests in ipc.rs and client.rs. Close coverage gaps for v2 profile up and switch by checking the encoded header, pinned revision, working directory and exact body against a synthetic fixture. Verify v1 raw commands and v3 observations against design.md.
- [x] 1.2 Exercise nil profile IDs, revision zero, oversized bodies and headers, truncated requests and wrong version/command pairs. Verify each is rejected before dispatch. Keep sanitized wire errors and test any demonstrated defect red before correcting it within the crate.
- [x] 1.3 Exercise a socket peer closing after it reads one complete switch or check. Assert OutcomeUnknown and one submission. Exercise observe under the same conditions and assert Unavailable. Confirm an explicit legacy protocol rejection returns InvalidFrame.

## 2. Hand off to integration

- [x] 2.1 Run `cargo test --locked -p moth-transport` including endpoint ownership tests. Give the integration owner the branch revision, version matrix, passing test names and any cross-crate mismatch with a reproducer.

## Verification

| Request | Request version | Success status version | Evidence |
| --- | --- | --- | --- |
| Raw up, status, down | 1 | 1 | `legacy_binary_request_and_error_reply_match_fixed_frames`, `bodyless_requests_match_fixed_v1_and_v3_frames`, `machine_status_is_stable` |
| Profile up, switch | 2 | 1 | `profile_requests_match_fixed_v2_frames`, `legacy_daemon_rejects_profile_request_without_accepting_its_body` |
| Check, observe | 3 | 3 | `bodyless_requests_match_fixed_v1_and_v3_frames`, `observation_extension_preserves_the_supported_v3_reply`, `legacy_peer_rejects_observation_commands_without_replay` |

The reply envelope remains version 1. The v3 reply fixture verifies that a peer can omit check progress, and the listener compatibility tests cover omitted and unknown fault details.

`rejects_invalid_frames_before_dispatch` sends invalid identities, version and command combinations, a relative directory, oversized lengths and truncated frames to the verified server path. It checks the wire errors and fails if dispatch is called. `lost_reply_does_not_replay_the_submitted_request` checks one complete submission per exchange and distinguishes `OutcomeUnknown` for switch and check from `Unavailable` for observe and status. `incompatible_reply_reports_protocol_error` covers an incompatible reply envelope.

At base `4c855c9d6cc61d137567f8712de6846cc567f95e`, the change adds and extends tests. `cargo test --locked -p moth-transport` passed all 20 unit tests, including private endpoint, foreign entry and lock release checks. The test run needed permission to bind temporary pathname sockets because three existing tests hit a sandbox permission error. No cross-crate mismatch surfaced in the package checks.
