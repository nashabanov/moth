# Connection lifecycle

## Purpose

Give local clients a truthful view of the active session and an accountable owner for every acquired resource.

## ADDED Requirements

### Requirement: Checked startup

The controller SHALL check the resolved Xray executable's version against the tested compatibility policy, validate the exact configuration to be launched with that executable and reject unsupported input before starting the session process.

#### Scenario: Invalid input
- **WHEN** validation fails or the engine version is unsupported
- **THEN** status reports the failed stage and no session process starts.

### Requirement: Evidence of readiness

The controller SHALL distinguish live process, verified local SOCKS5 service and end-to-end reachability.

#### Scenario: Delayed listener
- **WHEN** the child is alive but its listener has not completed SOCKS5 method negotiation
- **THEN** the session stays Connecting until success, cancellation, exit or timeout.

#### Scenario: Local service available
- **WHEN** the owned live child's loopback listener successfully negotiates the expected method
- **THEN** status becomes Connected with local readiness verified and end-to-end connectivity untested.

### Requirement: Serialized ownership

The controller SHALL serialize lifecycle commands and retain responsibility for late acquisitions and failed releases.

#### Scenario: Stop during spawn
- **WHEN** down arrives during process creation
- **THEN** the controller cancels startup, takes ownership of any resulting child and completes cleanup before acknowledging successful shutdown.

#### Scenario: Incomplete cleanup
- **WHEN** release of a known resource cannot be confirmed
- **THEN** status identifies outstanding cleanup, up is rejected and down retries only outstanding work.

#### Scenario: Engine exit
- **WHEN** the active child exits unexpectedly
- **THEN** the controller invalidates readiness, reports the exit, reaps the child and retains the failure after cleanup until explicit recovery.
