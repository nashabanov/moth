## MODIFIED Requirements

### Requirement: On-demand daemon

The first valid activation or verification SHALL start an independent user daemon when its endpoint is absent. Concurrent requests SHALL converge on one owner. Status and down SHALL only contact an existing daemon. The installation SHALL omit login registration.

#### Scenario: Concurrent first use
- **WHEN** two clients submit equivalent starts against an absent endpoint
- **THEN** both observe one locally ready generation and one owner.

#### Scenario: Daemon unavailable
- **WHEN** status or down cannot reach the daemon
- **THEN** return nonzero with sanitized guidance without starting a process. Offline log reads remain available.

## ADDED Requirements

### Requirement: Own verification independently

The daemon SHALL admit at most one concurrent verification, preserve independent status access and give down priority over pending activation, switching and verification. It SHALL bind cancellation to an admitted attempt and retain ownership after client loss.

#### Scenario: Down races temporary child acquisition
- **WHEN** another client sends down while verification is acquiring a temporary child
- **THEN** prevent new acquisitions, account for and reap late resources, drain any primary session and report success only after both owners confirm cleanup.

#### Scenario: Interrupted cleanup
- **WHEN** the daemon cannot confirm release before the cleanup deadline
- **THEN** report remaining kinds, keep status and down available, reject new conflicting work and retry outstanding release on explicit down. Daemon shutdown obeys the same drain rule.
