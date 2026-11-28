# Tasks

## 1. Loss of daemon control

- [x] 1.1 Start with a failing CLI test for a refused private socket. Implement guidance for status, down and up. Verify nonzero exit, sanitized stderr, empty JSON stdout on error, preserved socket identity and bounded completion.
- [x] 1.2 Document the control-socket inspection and explicit retry in the README. Exercise absent endpoints, unsafe entries, concurrent bootstrap and lost mutation replies to verify their distinct behavior and absence of mutation replay.

## 2. Proxy listener diagnosis

- [x] 2.1 Begin with failing fixture tests for an occupied port and for inconclusive inspection. Classify observed evidence within the startup budget and keep inspection in the adapter. Verify both HTTP and SOCKS readiness and survival of a same-user decoy.
- [x] 2.2 Verify diagnostics with supported peer versions and current status JSON, including an early child exit without port evidence. Exercise down during inspection with deterministic events and confirm cleanup of every owned helper.
- [x] 2.3 Document how to inspect the configured port and verify the subsequent retry from a second client. Confirm the examples expose neither credentials nor raw engine output.

## 3. End-to-end recovery

- [x] 3.1 Extend the opt-in crash fixture with the exact CLI outcomes for a surviving socket and listener. Have the fixture owner resolve its own resources, then verify ordinary up and independent status, a preserved decoy and an empty ownership ledger after down. Run cargo fmt --check, cargo build --locked and cargo test --locked.

## 4. Present and verify recovery observations

- [x] 4.1 Drive admission, CLI exit, conflict, timeout, late response, down and switch with deterministic controller events. Expose atomic progress and last result using a compatible snapshot extension; verify old and new peers in both directions.
- [x] 4.2 Cover CLI and TUI with fixture clocks and a PTY: untested, checking with a previous result, timeout, recovery, unknown progress and clock skew. Verify age, unchanged timestamps and redacted destinations for SOCKS5 and HTTP.
- [x] 4.3 Run the two-origin and client-lifecycle fixtures against the revised views; verify that observing starts no new check and that failure or recovery at one origin leaves local readiness independent.

Future hardware acceptance follows the physical sleep scenario in the session-observations delta when a host window and independently awake origin become available.

Isolated network transitions and platform networking trials follow the [deferred macOS acceptance specification](../../../specs/macos-platform-acceptance/spec.md). These trials have no recorded passing result.

## Verification record

The loopback fixtures ran on macOS 27.0.1 (26A434), arm64, with synthetic and installed Xray 26.11.9. The commands and opt-in flags are in the [README verification section](../../../../README.md#verification).

- The crash fixture killed the daemon at five lifecycle barriers. Independent CLI requests gave the refused-socket diagnostic and preserved socket identity and the observed resources. In three interrupted-drain trials, the successor reported an occupied port while the orphan lease and independent listener remained live. The fixture owner released the orphan and its own stale resources. A second client confirmed normal readiness after up, and down left an empty ownership ledger. Final checks found no engine, helper, listener, private snapshot or control socket from the session. The separately owned decoy remained live.
- The two-origin fixture exercised rejects, a held response and destination recovery on SOCKS5 and HTTP. Independent origin request and TLS counters stayed unchanged during CLI and dashboard observation. The local generation and readiness timestamp stayed fixed throughout each run. In each proxy mode, five samples after the old origin attempted a late 503 retained the fresh check result and timestamp. Both sessions drained and the daemon removed its endpoint and snapshots.
- The client-lifecycle fixture killed the requesting CLI after origin receipt and exercised completion, down and switch. A separate observer retained the previous result while progress showed checking, and the competing check did not reach its origin. The 32 peer-stop and restart cycles preserved local readiness through the failed destination checks and verified recovery with explicit fresh checks. Each drain reaped the workers, removed private configs, released ports and returned daemon descriptor counts to idle.
