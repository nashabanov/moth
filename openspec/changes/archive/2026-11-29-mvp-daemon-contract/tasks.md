# Tasks

## 1. Admission and handoff acceptance

- [x] 1.1 Run the existing daemon switch and cleanup cases. Map their assertions to preflight rejection, old-drain failure, cancellation during staging and launch failure after handoff. Cover any missing case with the crate-local staged runner.
- [x] 1.2 Exercise a candidate preflight failure while a distinct profile is ready. Confirm the switch reports the candidate's fault and an independent status preserves the old generation, profile revision and local readiness.
- [x] 1.3 Hold a check open and observe through the dispatcher after dropping its waiter. Verify pending progress without a second check, cancellation on down or replacement, and an empty ownership ledger after successful cleanup.
- [x] 1.4 For each demonstrated daemon defect, run its failing regression first, make the smallest daemon-local correction and rerun the accepted sequence. Verify failed old cleanup retains ownership until explicit down and blocks candidate launch.

## 2. Integration handoff

- [x] 2.1 Run `cargo test --locked -p moth-daemon`. Report the revision, scenario-to-test mapping, typed outcomes and command result to the integration owner. Include any cross-crate mismatch with its reproducer.

### Acceptance results

Base revision `4c855c9d6cc61d137567f8712de6846cc567f95e`. The six baseline tests passed. After expanding the staged runner and dispatcher coverage, `cargo test --locked -p moth-daemon` passed all seven unit tests.

| Scenario | Daemon test | Verified result |
| --- | --- | --- |
| Candidate rejects preflight | `preflight_rejection_preserves_ready_profile` | Switch returns `Fault::Validation`. Independent status preserves the old generation, pinned profile revision, readiness timestamp and ownership. The candidate never launches. |
| Client disconnects during a check and replacement starts | `successful_switch_settles_pending_check_before_replacement` | Observe reports `Checking` and the prior timestamp. A duplicate returns `Error::Lifecycle(Fault::CheckInProgress)` and the checker receives no additional invocation. The old check is cancelled during drain, and the candidate sees the old ledger empty at launch. The replacement has idle progress and no check result. Down confirms empty ownership. |
| Down races a staged switch | `down_fences_pending_switch_and_conflicts` | Competing mutations return `Error::Lifecycle(Fault::Conflict)`. The live check and pending switch report cancellation. Down confirms empty ownership and delayed preparation cannot launch the candidate. |
| Old drain fails | `incomplete_old_drain_blocks_launch_until_explicit_recovery` | Switch returns `Fault::Cleanup`. Independent observe reports the old failed generation with a child still owned. Up returns `Fault::Conflict`. Explicit down clears ownership and the candidate never launches. |
| Candidate launch fails after handoff | `client_loss_does_not_cancel_accepted_launch_or_hide_start_failure` | The candidate only launches after old ownership clears. Independent status reports the candidate's generation and profile with `Fault::Spawn` after the switch caller leaves. |

The acceptance sequences reproduced no daemon-local behavior defect or cross-crate mismatch. The integration owner received this mapping for real process and socket verification.
