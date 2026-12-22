# terminal-dashboard Specification

## Purpose

Define keyboard actions and passive observation in the persistent terminal interface. [CLI presentation](../cli-presentation/spec.md) covers the inline selector.

## Requirements

### Requirement: Observe the shared session

Bare moth SHALL open a monochrome-readable list of named profiles, captured session state, actual ready endpoint, verification results and contextual actions. Opening, resizing, refreshing and closing SHALL issue no lifecycle mutation or probe.

#### Scenario: Offline or unsupported daemon

- **WHEN** the daemon cannot be contacted
- **THEN** distinguish absence from ambiguous ownership or incompatibility, and offer safe next actions, editing and logs.

#### Scenario: Terminal exit

- **WHEN** the user quits and later reopens during a ready session
- **THEN** restore terminal state and redisplay the same active connection without reconnecting.

#### Scenario: Empty list

- **WHEN** first launch finds no profiles
- **THEN** show an edit key and explain how to add the first profile, without starting Xray.

### Requirement: Explicit profile actions

TUI SHALL distinguish highlight, active identity, pending operation, last check and available actions. Arrow keys and j/k navigate, / searches, e edits, l reads logs and q detaches in list mode. In proxy mode Enter activates, p verifies and d disconnects.

#### Scenario: Selection becomes stale

- **WHEN** an entry disappears before confirmation
- **THEN** report it and require a fresh selection without changing the session.

#### Scenario: Concurrent clients

- **WHEN** an operation is pending or another client changes the session
- **THEN** continue observing status, permit proxy disconnect during startup, switch or verification, and refresh after conflicts without automatically retrying.

#### Scenario: System tunnel owns the daemon

- **WHEN** the dashboard observes a system tunnel
- **THEN** direct the user to `moth tunnel down` in a terminal and suppress proxy activation, verification and disconnect requests while that state is visible.

### Requirement: Present independent recovery evidence

The dashboard SHALL present readiness, pending verification and the previous result with its age and revision context independently. Historical results SHALL never imply continuous connectivity.

#### Scenario: Last check succeeded and a new check is pending

- **WHEN** the user starts a new verification
- **THEN** show its progress while preserving the prior result and original time.

#### Scenario: Older daemon omits progress

- **WHEN** current evidence is unavailable
- **THEN** indicate unknown or incompatible state and avoid inferring success.

#### Scenario: Destination fails on a locally ready proxy

- **WHEN** verification fails
- **THEN** label the request failure while preserving the locally ready endpoint.

### Requirement: Active session and profile list

The primary view SHALL identify the active session by captured name and readiness, using text markers legible without color. It SHALL preserve highlighted row, progress and access to actions across resizing.

#### Scenario: Compact terminal

- **WHEN** a user shrinks an 80x24 window to 40x12 and restores it with a different profile highlighted
- **THEN** show distinct highlight and active markers, endpoint and essential hints without overlapping content, retaining selection and issuing no command.

#### Scenario: Profile removed

- **WHEN** the running profile is removed or edited
- **THEN** retain the captured session name, distinguish a removed or changed saved entry and keep disconnect available.

#### Scenario: Fault evidence

- **WHEN** cleanup fails during a pending operation
- **THEN** display a retry-down action and access to attempt history independently of the highlighted profile.
