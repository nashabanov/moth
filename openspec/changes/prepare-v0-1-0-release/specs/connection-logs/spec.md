## ADDED Requirements

### Requirement: Distinguish admitted tunnel attempts

An admitted system tunnel SHALL retain its own named attempt, including observed readiness, failure and cleanup events. The attempt SHALL remain readable after the tunnel owner retires.

#### Scenario: Tunnel fails after an earlier proxy connection

- **WHEN** the tunnel loses its helper and releases its resources after an earlier proxy connection with the same profile name
- **THEN** the latest log identifies the tunnel attempt, sanitized reason and cleanup outcome separately from the previous proxy attempt.
