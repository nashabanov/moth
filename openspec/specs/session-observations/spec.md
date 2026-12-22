# session-observations Specification

## Purpose

Define how clients distinguish current listener readiness, pending verification and historical HTTPS results. [Profile latency](../profile-latency/spec.md) covers revision selection and isolation.

## Requirements

### Requirement: Explicit proxied reachability check

An explicit verification SHALL resolve the destination through the selected proxy, validate TLS and accept only a 2xx response from the fixed HTTPS origin within ten seconds of starting the request. Results SHALL disclose the origin and completion time and remain separate from local readiness.

#### Scenario: Known origin succeeds

- **WHEN** the controlled origin returns successful headers through the selected SOCKS5 or HTTP proxy
- **THEN** report elapsed time and bind the result to the attempt and exact revision.

#### Scenario: Failure while the local service is ready

- **WHEN** the origin redirects, TLS fails or the request expires
- **THEN** report the failed stage and preserve local readiness.

#### Scenario: Switch while checking

- **WHEN** a check borrows a ready generation that starts draining
- **THEN** cancel and settle the check and reject late results for the replacement.

### Requirement: Observable check progress

Observation SHALL show pending work independently of the last completed result and preserve its original age. Reading observations SHALL issue no network check.

#### Scenario: A client closes while checking

- **WHEN** an observer detaches during verification
- **THEN** another client can inspect progress or the terminal outcome, including cancellation, with the preceding result's original observation time.

#### Scenario: A check expires and a new check succeeds

- **WHEN** a late completion arrives after a newer attempt
- **THEN** the newer attempt retains its own result and timestamp.

#### Scenario: Switch or down during a pending check

- **WHEN** the checked generation drains or down cancels isolated verification
- **THEN** settle the affected work and do not apply its result to another revision.

#### Scenario: Physical sleep and fresh verification (unverified)

- **WHEN** a physical Mac resumes with a pre-sleep observation and an independent origin receives a fresh request
- **THEN** distinguish old evidence and fresh confirmation by attempt, revision and time. Record both clocks, generation, pending state, readiness, outcome and time to fresh reply. This hardware trial remains deferred and unverified.
