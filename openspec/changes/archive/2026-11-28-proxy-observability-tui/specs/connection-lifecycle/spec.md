# Connection lifecycle

## MODIFIED Requirements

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
