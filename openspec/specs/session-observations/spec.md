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

### Requirement: Observable check progress

The daemon SHALL expose check progress and the last completed destination result independently for the current generation. Checking and inspection SHALL preserve destination privacy. A failed destination check SHALL preserve independently verified local readiness.

#### Scenario: A client closes while checking

- **WHEN** the initiating CLI exits after the daemon admits a check
- **THEN** an independent observer sees the pending check and the previous result with its original timestamp. A concurrent check reports a check already in progress. Observation starts no new request.

#### Scenario: A check expires and a new check succeeds

- **WHEN** a timed-out request attempts to reply after a new check has completed in the same generation
- **THEN** the latest result and its completion timestamp still describe the new check, and check progress is idle.

#### Scenario: Switch or down during a pending check

- **WHEN** the generation is drained
- **THEN** its check is settled and a late response cannot change the replacement generation's progress or result.

#### Scenario: Future hardware acceptance after physical sleep

- **GIVEN** a physical Mac with a ready local proxy, an HTTPS request held at an independently awake origin, and a recorded pre-sleep generation and check timestamp
- **WHEN** the Mac sleeps and wakes and the operator submits a distinguishable fresh check after the pending request settles
- **THEN** the observer can distinguish pre-sleep evidence from the fresh check. Confirm post-wake reachability only when the fresh request reaches the origin and the client receives its successful response. Record both clocks, local readiness, pending state, command outcome and time to fresh confirmation. Execution is deferred to a future hardware acceptance run.
