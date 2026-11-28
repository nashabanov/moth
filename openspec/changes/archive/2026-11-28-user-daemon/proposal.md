# User daemon and independent CLI commands

## Why

Today the process running `moth up` also owns Xray. A script needs to start a connection, exit and let another invocation inspect or stop that same session. This is the second and final milestone of the proposed MVP.

## What Changes

- Start the daemon automatically on the first valid `moth up` when its endpoint is absent. Concurrent callers converge on one daemon. Login registration is outside this milestone.
- Give one user daemon ownership of the controller, Xray and all pending cleanup across CLI invocations.
- **BREAKING** Change `moth up --config PATH` into a one-shot client. A successful reply means verified local readiness. Use `moth down` to stop a session after the client exits.
- Add `moth status` and `moth status --json` for a consistent snapshot during startup, operation and cleanup.
- Serve authorized local clients over a private Unix domain socket. Distinguish an unreachable daemon from a reachable daemon reporting Disconnected.

## Capabilities

### New Capabilities

- `daemon-control` covers endpoint ownership, command delivery, client lifetime, script output and daemon shutdown.

### Modified Capabilities

None. The daemon exposes the existing connection-lifecycle contract across a process boundary.

## Impact

Keep the single Rust package. The CLI entry point becomes a client and the daemon hosts the existing Tokio controller and concrete Xray effects. Update CLI process tests, README examples and the real-engine contract entry point. Profiles, subscriptions, TUI, system networking and crash recovery belong to later milestones.
