## 1. Establish contracts
- [ ] 1.1 Review the proposed input subset, state table, deadlines and status semantics before coding.
- [ ] 1.2 Establish a tested Xray version and command matrix and verify macOS listener attribution with an occupied-port race fixture.

## 2. Implement supervision
- [ ] 2.1 Model commands, snapshots, errors, generation and ownership transitions. Exercise duplicate requests, cancellation and stale events with deterministic tests.
- [ ] 2.2 Resolve the executable, check version and validate the launch snapshot. Cover missing, unsupported and timed-out helpers.
- [ ] 2.3 Supervise the child, verify SOCKS negotiation and observe exit. Test delayed readiness, foreign listeners and exit during probe.
- [ ] 2.4 Implement bounded stop, reap and cleanup retry. Inject partial failures and verify ownership invariants.

## 3. Exercise the vertical slice
- [ ] 3.1 Wire foreground up to the controller. Print status transitions and map shutdown signals to down.
- [ ] 3.2 Run the real-engine loopback scenario and termination tests on each claimed version. Document observed compatibility and foreground limits.
