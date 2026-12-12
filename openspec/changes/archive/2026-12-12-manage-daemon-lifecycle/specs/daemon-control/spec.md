## MODIFIED Requirements

### Requirement: On-demand daemon

The first valid activation or verification SHALL start an independent user daemon when its endpoint is absent. Concurrent requests SHALL converge on one owner. Session commands `moth status` and `moth down` SHALL only contact an existing daemon. The installation SHALL omit login registration.

#### Scenario: Concurrent first use
- **WHEN** two clients submit equivalent starts against an absent endpoint
- **THEN** both observe one locally ready generation and one owner.

#### Scenario: Daemon unavailable
- **WHEN** `moth status` or `moth down` cannot reach the daemon
- **THEN** return nonzero with sanitized guidance without starting a process. Offline log reads remain available.

#### Scenario: Reconnect after explicit shutdown

- **WHEN** a user confirms a current profile in `moth up` or runs `moth up NAME` with a valid profile after daemon shutdown
- **THEN** Moth automatically starts the daemon and waits for verified session readiness before reporting success.

#### Scenario: No activation submitted

- **WHEN** the daemon is absent and the user cancels the picker or supplies an unknown profile
- **THEN** the daemon remains absent.

## ADDED Requirements

### Requirement: Start the daemon independently

`moth daemon up` SHALL ensure one compatible daemon is accepting work within the startup deadline without requiring a profile or changing any session.

#### Scenario: Start without profiles

- **WHEN** two clients request daemon startup with no daemon or saved profiles
- **THEN** both succeed against one independent owner and a later status reports Disconnected.

#### Scenario: Reuse an active daemon

- **WHEN** daemon up runs during an active session
- **THEN** it succeeds with the same daemon, profile revision and session generation.

### Requirement: Stop the daemon explicitly

`moth daemon down` SHALL contact only an existing daemon, reject new work once shutdown is admitted, settle accepted work and confirm cleanup and endpoint release before reporting success. The daemon SHALL then exit. Client loss SHALL leave accepted shutdown in progress.

#### Scenario: Already stopped

- **WHEN** daemon down confirms absence of both endpoint and owner
- **THEN** it succeeds without launching a process.

#### Scenario: Concurrent shutdown during activation or verification

- **WHEN** shutdown is accepted while activation, switching or verification is in progress and another client joins the shutdown
- **THEN** the daemon cancels pending work, settles late acquisitions and releases the active session once before confirming completion to both clients.

#### Scenario: Cleanup remains outstanding

- **WHEN** shutdown cannot confirm cleanup by the deadline
- **THEN** the command exits 1 with sanitized recovery guidance and the owner remains available for status and cleanup retry while refusing new work.

#### Scenario: Uncertain daemon state

- **WHEN** either daemon command encounters an unsafe, persistently refusing or incompatible endpoint, or loses the completion reply
- **THEN** it fails within a bounded wait with actionable sanitized guidance, preserves unrelated resources and never replays a mutation or launches a replacement.

#### Scenario: Stop a connected proxy

- **WHEN** a user runs `moth daemon down` with a connected proxy
- **THEN** the proxy listener and engine are released before shutdown succeeds and a subsequent `moth status` reports the daemon unavailable unless another client started it.
