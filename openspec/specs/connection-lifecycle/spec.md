# connection-lifecycle Specification

## Purpose

Define when a proxy is locally ready and who owns resources through startup, cancellation and release. [Daemon control](../daemon-control/spec.md) covers ownership across clients.

## Requirements

### Requirement: Checked startup

The controller SHALL check the resolved Xray executable's version against the tested compatibility policy, validate the exact configuration to be launched with that executable and reject unsupported input before starting the session process.

#### Scenario: Supported outbound

- **WHEN** the trusted JSON selects one VLESS or Trojan server over raw TCP and one explicit unauthenticated loopback SOCKS inbound
- **THEN** the controller checks the supported fields and submits the exact accepted bytes for engine validation before launch.

#### Scenario: HTTP profile startup

- **WHEN** a file or saved JSON profile specifies one unauthenticated loopback HTTP inbound and a supported outbound
- **THEN** startup validates the exact accepted bytes and uses an HTTP-specific local readiness check.

#### Scenario: Invalid input

- **WHEN** validation fails or the engine version is unsupported
- **THEN** status reports the failed stage and no session process starts.

### Requirement: Evidence of readiness

The controller SHALL distinguish live process, verified local service for the selected SOCKS5 or HTTP protocol and end-to-end reachability.

#### Scenario: Delayed listener

- **WHEN** the child is alive but its listener has not completed SOCKS5 method negotiation
- **THEN** the session stays Connecting until success, cancellation, exit or timeout.

#### Scenario: Local service available

- **WHEN** the owned live child's loopback listener successfully negotiates the expected method
- **THEN** status becomes Connected with local readiness verified and end-to-end connectivity untested.

#### Scenario: Local HTTP service available

- **WHEN** the owned live child's loopback listener gives the expected HTTP proxy response to a local protocol challenge
- **THEN** the generation becomes Connected without contacting an external origin.

#### Scenario: Foreign listener

- **WHEN** a foreign process answers the local challenge or ownership is ambiguous
- **THEN** startup fails within the readiness budget and leaves the foreign listener untouched.

### Requirement: Observable controller commands

The controller SHALL serve Status from one immutable snapshot of the last processed event, including during startup and cleanup. It SHALL join equivalent Up requests during startup and return the current ready snapshot for equivalent requests while Connected. Equivalence requires identical accepted configuration bytes and execution context.

#### Scenario: Concurrent starts

- **WHEN** an equivalent Up arrives during startup
- **THEN** both callers receive the outcome of one generation and at most one session child is launched.

#### Scenario: Conflicting input

- **WHEN** Up supplies different input while Connecting or Connected
- **THEN** it returns Conflict and the active generation continues.

#### Scenario: Status during an effect

- **WHEN** Status is queried while a probe or release is pending
- **THEN** it returns without waiting for the effect and reports the generation, phase, last observed process state, local readiness with observation time when verified, untested end-to-end reachability, any sanitized error stage and outstanding resource kinds.

### Requirement: Serialized ownership

The controller SHALL serialize lifecycle commands and retain responsibility for late acquisitions and failed releases.

#### Scenario: Stop during spawn

- **WHEN** Down is accepted while spawn is pending
- **THEN** the controller enters Disconnecting and resolves every pending Up with Cancelled in that decision. Concurrent Down callers join the same drain.
- **WHEN** spawn subsequently returns a child handle
- **THEN** the original generation takes ownership and reaps the child after termination. Late probe success cannot restore readiness. Down succeeds with status Disconnected only after all work settles and ownership is empty.

#### Scenario: Incomplete cleanup

- **WHEN** release of a known resource cannot be confirmed
- **THEN** Down returns a cleanup error, Status reports Failed with the outstanding resource kinds, Up is rejected and a subsequent Down retries only outstanding work.

#### Scenario: Engine exit

- **WHEN** the active child exits unexpectedly
- **THEN** the controller invalidates readiness, reports the exit, reaps the child and retains the failure after cleanup until explicit recovery.

### Requirement: Diagnose proxy listener conflicts

Startup SHALL distinguish affirmative evidence of a conflicting listener on the configured loopback endpoint from an inconclusive ownership check. Diagnostics SHALL identify the affected resource and the next verification step, preserve unrelated listeners and omit sensitive configuration, user paths and engine output.

#### Scenario: Survivor occupies the configured port

- **WHEN** a successor can reach the daemon and startup establishes that another listener occupies the configured proxy port
- **THEN** up fails within the startup budget, identifies the proxy port conflict and directs the user to inspect the configured listener before retrying. The surviving listener continues to serve its owner.

#### Scenario: Ownership could not be verified

- **WHEN** the ownership probe fails or returns incomplete evidence during startup
- **THEN** the session cannot become ready and the diagnostic explains how to check listener ownership without attributing the listener to any predecessor.

#### Scenario: Failure during inspection

- **WHEN** the user stops the session while a diagnostic probe is pending
- **THEN** the controller cancels and settles its work using the existing cleanup contract. A late probe result cannot publish readiness or authorize releasing another process.

### Requirement: Preserve observed snapshot replacements

Cleanup SHALL compare the current snapshot entry with the original file identity and preserve a detected replacement.

#### Scenario: Another file occupies the snapshot path

- **WHEN** the original snapshot is replaced before disconnect
- **THEN** the unrelated file survives and the daemon reports outstanding snapshot cleanup.
- **WHEN** its owner removes the replacement and the user retries down
- **THEN** cleanup confirms absence and releases outstanding ownership.
