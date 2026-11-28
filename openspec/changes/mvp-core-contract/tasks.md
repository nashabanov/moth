# Tasks

## 1. Model and controller acceptance

- [ ] 1.1 Run the lifecycle and observation tests in `moth-core`. Map assertions for pinned profile revision, generation reset, missing traffic samples and counter decreases to their test names. Add deterministic coverage only where an assertion is missing.
- [ ] 1.2 Drive two check IDs in one generation and a later replacement generation. Deliver a stale completion and a stale traffic event. Verify that the current result, progress, timestamp and bytes still belong to the current check and generation.
- [ ] 1.3 Exercise controller admission with the existing fake runner. Confirm that waiter loss preserves accepted work, status reads do not invoke the checker, overlap returns the existing conflict fault, and down cancels the pending operation.
- [ ] 1.4 For each demonstrated defect, run a failing regression first, correct the model or controller within the crate, then rerun the original sequence. Record passing existing coverage for contracts already met.

## 2. Integration handoff

- [ ] 2.1 Run `cargo test --locked -p moth-core`. Give the integration owner the revision, scenario-to-test mapping and command result, plus any cross-crate mismatch with its reproducer.
