# Tasks

## 1. Model and controller acceptance

- [x] 1.1 Run the lifecycle and observation tests in `moth-core`. Map assertions for pinned profile revision, generation reset, missing traffic samples and counter decreases to their test names. Add deterministic coverage only where an assertion is missing.
- [x] 1.2 Drive two check IDs in one generation and a later replacement generation. Deliver a stale completion and a stale traffic event. Verify that the current result, progress, timestamp and bytes still belong to the current check and generation.
- [x] 1.3 Exercise controller admission with the existing fake runner. Confirm that waiter loss preserves accepted work, status reads do not invoke the checker, overlap returns the existing conflict fault, and down cancels the pending operation.
- [x] 1.4 For each demonstrated defect, run a failing regression first, correct the model or controller within the crate, then rerun the original sequence. Record passing existing coverage for contracts already met.

## 2. Integration handoff

- [x] 2.1 Run `cargo test --locked -p moth-core`. Give the integration owner the revision, scenario-to-test mapping and command result, plus any cross-crate mismatch with its reproducer.

## Core acceptance evidence

Base revision `4c855c9d6cc61d137567f8712de6846cc567f95e`.

| Scenario | Passing test |
| --- | --- |
| A profile revision stays pinned through readiness and a rejected update, then changes with the replacement generation | `connected_generation_keeps_its_pinned_profile_revision_until_replacement` |
| A replacement starts with fresh observations. Stale checks within a generation and stale checks and traffic across generations preserve the current result, progress, timestamps and bytes. | `diagnostic_failures_and_late_samples_cannot_change_session_readiness` |
| Missing traffic samples and decreasing counters mark discontinuities; valid zero remains distinguishable. | `observations::tests::missing_samples_counter_decreases_and_reappearance_mark_gaps` |
| A dropped waiter leaves the admitted check and previous result visible. Status reads do not invoke the checker, overlap returns `Fault::CheckInProgress` and down drops the pending checker future. | `controller::diagnostic_tests::admitted_check_is_visible_after_its_waiter_exits` |
| Down replies to a pending caller with `Fault::Cancelled` and the next start has no completed check. | `controller::diagnostic_tests::serialized_admission_cancels_one_check_and_rejects_overlap` |

`cargo test --locked -p moth-core` passed all 12 baseline tests and all 13 tests with the added assertions. The focused sequences demonstrated no production defect. The integration owner verifies cross-crate behavior with the assembled daemon and adapter.
