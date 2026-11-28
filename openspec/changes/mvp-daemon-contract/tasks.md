# Tasks

## 1. Admission and handoff acceptance

- [ ] 1.1 Run the existing daemon switch and cleanup cases. Map their assertions to preflight rejection, old-drain failure, cancellation during staging and launch failure after handoff. Cover any missing case with the crate-local staged runner.
- [ ] 1.2 Exercise a candidate preflight failure while a distinct profile is ready. Confirm the switch reports the candidate's fault and an independent status preserves the old generation, profile revision and local readiness.
- [ ] 1.3 Hold a check open and observe through the dispatcher after dropping its waiter. Verify pending progress without a second check, cancellation on down or replacement, and an empty ownership ledger after successful cleanup.
- [ ] 1.4 For each demonstrated daemon defect, run its failing regression first, make the smallest daemon-local correction and rerun the accepted sequence. Verify failed old cleanup retains ownership until explicit down and blocks candidate launch.

## 2. Integration handoff

- [ ] 2.1 Run `cargo test --locked -p moth-daemon`. Report the revision, scenario-to-test mapping, typed outcomes and command result to the integration owner. Include any cross-crate mismatch with its reproducer.
