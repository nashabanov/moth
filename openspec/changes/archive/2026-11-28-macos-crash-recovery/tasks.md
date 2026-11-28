# Tasks

## 1. Establish ownership evidence

- [x] 1.1 Inventory the engine, helper, listener, snapshot, daemon lock and socket. Specify observable identities, independent fixture ownership evidence and expected behavior after each owner exits.
- [x] 1.2 Build an opt-in isolated harness with deterministic stage barriers, bounded waits, independent cleanup and same-user decoys.

## 2. Inject failures

- [x] 2.1 Run child and daemon exit cases during startup, readiness, switch and drain. Capture residual resources and results of status, down and a subsequent up.
- [x] 2.2 Exercise substituted files, a foreign listener, simulated PID reuse and replacement between verification and release. Assert that decoys survive each case.
- [x] 2.3 Repeat candidate recovery with concurrent startup and interrupted cleanup. Check convergence and compare the final inventory with the fixture manifest.

## 3. Record the decision

- [x] 3.1 Publish a per-resource decision table with required identity evidence, operator guidance for ambiguity, observed cleanup and any prerequisite for a production proposal.
