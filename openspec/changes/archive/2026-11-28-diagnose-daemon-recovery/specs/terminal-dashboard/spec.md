## ADDED Requirements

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
