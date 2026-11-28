# session-observations Specification

## Purpose

Give terminal users and scripts bounded, attributable evidence about the performance of the current proxy session.

## Requirements

### Requirement: Explicit proxied reachability check

An explicit check SHALL contact a user-selected HTTPS origin through the current ready proxy, verify TLS and report the generation, observation time and result. Success requires a 2xx response and includes elapsed milliseconds from proxy connection through receipt of response headers. A check SHALL have a total deadline of ten seconds and omit the destination from shared output.

#### Scenario: Known origin succeeds
- **WHEN** the user checks a controlled origin through a ready SOCKS5 or HTTP session
- **THEN** the origin sees the proxied request and the client receives a successful timed observation for that generation.

#### Scenario: Failure while the local service is ready
- **WHEN** TLS verification fails, the origin redirects, or the check times out
- **THEN** the command fails with a sanitized stage, local readiness is preserved and the daemon records the failed observation.

#### Scenario: Switch while checking
- **WHEN** the checked generation stops or is replaced during a check
- **THEN** the caller receives cancellation and a late result cannot appear on the replacement generation.

### Requirement: Generation-scoped traffic samples

The daemon SHALL expose timestamped received and sent byte counts for the currently observed sockets of the owned Xray process. An unavailable or discontinuous sample SHALL be distinguishable from a valid zero. Scripts SHALL be able to read counters and latest check evidence in one versioned generation snapshot without initiating a reachability check.

#### Scenario: Traffic crosses a controlled peer
- **WHEN** a transfer through the live proxy completes between two valid samples
- **THEN** the later sample records increased counts for that same process and generation.

#### Scenario: Replacement or missing evidence
- **WHEN** the process changes, the reported sockets disappear or counters decrease or sampling fails
- **THEN** no previous generation's totals are attributed to the current process and the client can identify unavailable measurements.
