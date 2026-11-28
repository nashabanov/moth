# terminal-dashboard Specification

## Purpose

Let a user inspect and control the shared proxy session from a keyboard-driven terminal.

## Requirements

### Requirement: Observe the shared session

The TUI SHALL display daemon availability, active generation and profile, lifecycle phase, local readiness, latest reachability observation and traffic sample. Opening, refreshing or leaving the view SHALL send no lifecycle mutation or external probe.

#### Scenario: Offline or unsupported daemon
- **WHEN** the user opens the dashboard with an absent or incompatible daemon
- **THEN** it shows an actionable offline or compatibility state, remains responsive and permits exit.

#### Scenario: Terminal exit
- **WHEN** the user quits, interrupts the client or encounters a terminal error
- **THEN** the client restores the terminal on handled exit and an accepted daemon operation continues independently.

### Requirement: Explicit profile actions

The TUI SHALL address selections by stable profile ID, submit each explicit start, switch or stop through the existing daemon contracts and display the observed outcome or sanitized error.

#### Scenario: Selection becomes stale
- **WHEN** a refresh removes the selected profile before the user activates it
- **THEN** the client reports that the selection is unavailable and leaves the active generation intact.

#### Scenario: Concurrent clients
- **WHEN** a second client changes the session or an action returns a conflict or unknown outcome
- **THEN** the dashboard refreshes daemon state and requires a new user action before submitting another mutation.

### Requirement: Present independent recovery evidence

The dashboard SHALL present local readiness separately from the most recent explicit destination check and whether a new check is pending. It SHALL show the last result's age when calculable, retain its observation timestamp and keep destinations private.

#### Scenario: Last check succeeded and a new check is pending

- **WHEN** another client starts a check while the dashboard is open
- **THEN** the dashboard shows that the check is in progress alongside the previous result and its age. Refreshing the view sends no external probe.

#### Scenario: Older daemon omits progress

- **WHEN** an otherwise supported daemon supplies a completed check without progress information
- **THEN** the dashboard displays the available observation and indicates that progress is unknown.

#### Scenario: Destination fails on a locally ready proxy

- **WHEN** an explicit check reports a connection, response or timeout failure
- **THEN** the dashboard identifies that destination-check outcome and retains the separately observed local state. It does not infer that every destination failed.
