## MODIFIED Requirements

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
