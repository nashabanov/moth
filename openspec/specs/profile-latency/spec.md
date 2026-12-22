# profile-latency Specification

## Purpose

Define which saved revision and listener an explicit ping uses and how isolated work ends. [Session observations](../session-observations/spec.md) defines request timing and publication of results.

## Requirements

### Requirement: Verify a selected profile revision

Ping SHALL verify the selected saved revision with a bounded TLS-verified HTTPS HEAD through its outbound to the disclosed fixed origin. Success requires 2xx response headers. Both outcomes SHALL identify the destination, elapsed time and observation time or age. TCP, ICMP and local readiness alone cannot establish success.

#### Scenario: Verify an inactive revision in isolation

- **WHEN** ping selects an inactive profile, even one configured for the active session's port
- **THEN** the origin receives the request through the selected outbound, the active listener continues serving, and temporary engine, files, sockets and helpers are released before success.

#### Scenario: Reuse the matching ready listener

- **WHEN** the selected revision is exactly the ready revision
- **THEN** use that owned listener, retaining its readiness even if the request fails. TLS errors, redirects and timeouts produce failure with a safe reason and elapsed time.

#### Scenario: Cancel an isolated verification

- **WHEN** the user cancels during preflight, launch, request or cleanup
- **THEN** settle only that attempt, retain responsibility for late acquisitions, report any outstanding cleanup and leave the active session usable.

#### Scenario: Change during measurement

- **WHEN** the profile is edited or replaced before a result arrives
- **THEN** the result belongs to the tested revision only. The replacement has no recorded check until explicitly tested.
