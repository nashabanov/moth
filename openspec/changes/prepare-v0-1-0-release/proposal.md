# Qualify Moth v0.1.0 for public release

## Why

Moth already exposes the first release workflows. Earlier runs cover different revisions, machines and package sources, leaving gaps in crash recovery, connectivity and public installation evidence.

## What Changes

- Freeze the existing CLI, TUI, menu, proxy, tunnel and engine matrix. Review the [audit](readiness.md) before authorizing any fixes.
- Require independent evidence of truthful status, accountable cleanup and ordinary connectivity after interruptions. Reuse the [acceptance matrix](acceptance.md).
- Qualify the [distribution lifecycle](distribution.md) on the remote release candidate before creating a stable tag. Reserve stable source and draft identity checks for publication review. Keep the menu on Homebrew and its ZIP inside CI.
- Prepare concise [public documentation](public-docs.md) and record separate [tag and publication decisions](release.md).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `macos-platform-acceptance` adds release evidence requirements for interrupted sessions and installed packages on macOS.
- `daemon-control` and `connection-lifecycle` clarify process ownership after daemon loss and snapshot replacement.
- `terminal-dashboard` and `macos-menu-bar` distinguish proxy actions from CLI-only tunnel management.
- `connection-logs` covers the lifetime of admitted tunnel evidence.

## Impact

Stabilization adds a private lifetime channel for proxy cleanup, preserves the public IPC contract and introduces no new workspace edges. Confirmed fixes and local trials are recorded in [the implementation report](verification.md). Privileged trials and release operations remain separate. Diagnostics proposals remain independent.
