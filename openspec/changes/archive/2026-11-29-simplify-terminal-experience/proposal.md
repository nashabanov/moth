# Simplify the terminal experience

## Why

Today a user can start a configuration, an unsaved link or a catalog ID, yet cannot answer “does this saved profile work?” without connecting it first. The technical MVP established ownership and readiness. The first release should make four tasks easy to discover and complete from one terminal.

## What Changes

- **BREAKING** Manage named profiles through one external-editor transaction. Open the profile list with bare `moth`. Use the same explicit selection and activation rules in both clients.
- **BREAKING** Publish only `edit`, `up [profile]`, `down`, `ping [profile]`, `logs [profile]` and `status [--json]`, plus standard help and version. Drop UUID arguments, subscriptions, direct inputs, default links and dashboard preferences.
- Verify a selected revision on demand with a real HTTPS request, including while another profile serves traffic. Show where it went, how long it took and when it happened.
- Keep a private bounded history of attempts. Expose useful failure and cleanup evidence after a process or client exits.
- Retain the supported VLESS/Trojan matrix, managed Xray, private IPC and serialized session handoff. Preserve old files and offer a reviewed migration through the editor. Pre-release scripts using removed commands require changes.

## Capabilities

### New Capabilities

- `connection-logs` records and reads sanitized attempt history.

### Modified Capabilities

- `cli-presentation` defines names, terminal detection, output streams and interruption.
- `connection-profiles` defines editing, migration, activation and selection.
- `client-preferences` retires configurable startup and dashboard behavior.
- `subscription-refresh` retires fetching and source management.
- `profile-latency` defines verification of a pinned active or inactive input.
- `session-observations` narrows evidence to explicit checks and removes traffic sampling.
- `daemon-control` admits isolated verification and exposes its progress and cleanup.
- `terminal-dashboard` defines the profile list, actions, resize and detach behavior.

## Impact

All client entry points, profile persistence, daemon admission, IPC, Xray observation effects, presentation tests and user documentation change. The core lifecycle contract and deferred platform acceptance remain applicable. The proposed release scope is in [the baseline](../../../../docs/baseline.md). Review the [design](design.md), [surface inventory](inventory.md), [terminal examples](terminal.md) and [delivery sequence](tasks.md) together. Subscription management, automatic selection or monitoring, privileged routing, general telemetry and GUI work are outside this release.
