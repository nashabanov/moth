# Diagnose loss of daemon control and guide recovery

## Why

In five abrupt daemon exits, the leftover control socket prevented the client from obtaining a session snapshot. Even after the fixture owner moved the socket, a surviving engine could still occupy the configured port. Users need to know which check failed and how to verify recovery. [Crash study](../archive/2026-11-28-macos-crash-recovery/results.md)

## What Changes

- Explain loss of daemon control and the resulting uncertainty about the running proxy in CLI errors.
- Distinguish an observed occupied proxy port from inconclusive ownership checks and from an unreachable control socket. Give a concrete verification step for each.
- Document an operator-assisted retry and exercise it with a surviving engine, a same-user decoy and a fresh client.
- Show the age and outcome of the last explicit destination check separately from local readiness, and expose whether the daemon is currently checking. Explain a concurrent check conflict even after the original CLI exits.

## Capabilities

### New Capabilities

### Modified Capabilities

- `daemon-control` — report loss of control, preserve ambiguous resources and guide an explicit retry.
- `connection-lifecycle` — distinguish evidence of a listener conflict from inability to establish readiness.
- `session-observations` — expose generation-scoped check progress alongside the last completed result.
- `terminal-dashboard` — show check age and progress and preserve destination privacy.

## Impact

The change affects CLI diagnostics, the observation snapshot, dashboard, transport and Xray adapter, tests and troubleshooting documentation. Existing peers and scripts must continue to work. Automatic adoption of orphaned processes, a persistent ownership ledger, TUN and network-transition policy are outside this change.
