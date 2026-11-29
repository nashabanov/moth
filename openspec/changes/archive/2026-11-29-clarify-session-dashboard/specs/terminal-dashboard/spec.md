# Session activity and identity

## ADDED Requirements

### Requirement: Session activity and identity

The dashboard SHALL derive a labeled, colored activity indicator from lifecycle and recent directional traffic, identify the captured session input and display observed errors independently of selection.

#### Scenario: Traffic changes

- **WHEN** a connected generation supplies comparable samples showing both directions, then an unchanged pair
- **THEN** show green Active then amber Idle while local readiness remains visible.

#### Scenario: Telemetry gaps

- **WHEN** a counter resets, the generation changes, evidence exceeds three seconds or only one direction advances
- **THEN** show unknown until comparable fresh samples exist, or Sending/Receiving for measured one-way activity.

#### Scenario: Profile removed

- **WHEN** a running Trojan JSON profile disappears from the catalog and a VLESS link is selected
- **THEN** the active panel still shows Trojan, JSON, its local inbound and captured transport/security.

#### Scenario: Fault evidence

- **WHEN** the destination check fails while the session is ready, or cleanup fails while stopping
- **THEN** label the check failure separately from local readiness and surface the cleanup failure and available recovery action.
