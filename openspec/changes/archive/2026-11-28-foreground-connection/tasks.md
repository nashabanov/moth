# Tasks

Follow the TDD rule in AGENTS.md for each behavior below. Run the contract test, confirm the expected failure, implement the smallest passing change and keep the suite green while refactoring.

## 1. Review the contracts

- [x] 1.1 Review the input subset, command results and state table. Record each async stage's owner, deadline, cancellation path and evidence of release. Check the inventory includes pending spawn, helpers, probes, streams and private files.

## 2. Implement the pure lifecycle model

- [x] 2.1 Start with stop during spawn. Drive Up, pending spawn and Down directly into the model. Assert immediate Cancelled for Up, Disconnecting for Status and a pending Down. Deliver a late child and probe success, then confirm reaping and final release. Only the final release may complete Down with Disconnected.
- [x] 2.2 Test equivalent starts joining during Connecting and returning the current snapshot during Connected. Vary accepted bytes and context independently and assert Conflict without starting another generation.
- [x] 2.3 Test concurrent stops joining one drain, Up rejected during drain and a lost waiter leaving accepted work intact. Assert Down on Disconnected succeeds immediately.
- [x] 2.4 Permute probe, exit and deadline events with injected timestamps. Assert snapshots reflect the last processed event, readiness cannot revive after observed exit and stale observations cannot change a newer generation.
- [x] 2.5 Inject partial cleanup failure. Assert Failed retains outstanding kinds and the primary cause, Up is blocked and a second Down retries only outstanding releases.

## 3. Connect the controller and effects

- [x] 3.1 Drive the Tokio controller with a suspended fixture effect. Confirm Status responds during the suspension and the stop-during-spawn sequence produces the same replies as the pure model.
- [x] 3.2 Establish the version and command matrix against installed Xray on macOS. Record the tested versions, validation and launch commands, and observed results using synthetic loopback input.
- [x] 3.3 Test missing and unsupported executables, invalid or ambiguous inputs and timed-out helpers. Change PATH and the source JSON after validation and verify launch still uses the resolved executable, accepted bytes and original execution context.
- [x] 3.4 Verify macOS listener attribution with an occupied-port race fixture. Test delayed bind, rejected SOCKS methods, uncertain ownership and exit during probe. Publish timestamped readiness only for the owned live child's successful no-auth negotiation.
- [x] 3.5 Exercise bounded shutdown with a child that ignores termination and produces large output. Verify escalation, reap, joined tasks, preservation of user input and removal of owned files. Inject a release error and confirm retry clears the remaining obligation.
- [x] 3.6 Put synthetic configuration and output markers in failure fixtures. Verify status and diagnostics expose an actionable stage and omit both markers.

## 4. Exercise the foreground session

- [x] 4.1 Test foreground up with a fixture child. Verify state output, then send interrupt and termination signals in separate runs and confirm the host waits for the cleanup outcome.
- [x] 4.2 Run the separately selectable real-engine contract suite for each claimed version on macOS. Document observed startup, negotiation and teardown results and foreground limits.
- [x] 4.3 Run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked` with the synthetic baseline independent of an installed Xray.
