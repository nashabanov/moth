# Spec Delta

## ADDED Requirements

### Requirement: Preserve evidence after session worker loss

The daemon SHALL invalidate readiness on unexpected worker loss, retain unconfirmed ownership and withhold successful cleanup from commands and history until release is verified for that generation.

#### Scenario: Worker disappears while an engine survives

- **WHEN** a proxy or tunnel worker dies during startup, service or drain and its engine still holds a resource
- **THEN** status shows outstanding ownership, conflicting starts fail and shutdown cannot succeed
- **AND** if the cleanup deadline expires, the client receives a failure with recovery guidance and the daemon remains available for status and retry.

#### Scenario: Retry after partial release

- **WHEN** the user retries down after losing the worker
- **THEN** Moth reconciles remaining resources within the cleanup deadline and reports success only after confirming release
- **AND** an unrelated process or a late event from another generation cannot authorize release.

### Requirement: Preserve crash diagnostics for a matching lock record

Passive clients SHALL distinguish an absent endpoint from a verified refusing socket even when an unlocked daemon record identifies that socket.

#### Scenario: Daemon dies leaving its socket and record

- **WHEN** status in JSON mode or down encounters that pair
- **THEN** it exits nonzero with unknown state and inspection guidance on stderr, emits no snapshot and leaves both entries untouched.
