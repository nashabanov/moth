## Why

Moth asks users to stop the daemon before upgrades but provides no public command to do so. Users also need a way to start the daemon independently of a profile.

## What Changes

- Add `moth daemon up` to ensure the user daemon is ready without connecting or changing a session.
- Add `moth daemon down` to disconnect, wait for cleanup and stop the daemon. Repeating either command succeeds when the requested state is already confirmed.
- Preserve automatic startup for valid `moth up [NAME]` requests, including after explicit shutdown. Keep `moth down` scoped to the session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `daemon-control` defines explicit startup, graceful shutdown and interaction with automatic startup.
- `cli-presentation` exposes the commands and their script-visible outcomes.
- `macos-system-vpn` recognizes daemon shutdown as a way to end forwarding while keeping the helper installed.

## Impact

The root CLI, moth-transport and moth-daemon need changes to command routing and private IPC. Update synthetic integration tests, CLI help and README upgrade guidance. No new dependencies, persistent service registration or helper installation changes are required.
