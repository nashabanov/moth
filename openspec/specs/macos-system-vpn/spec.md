# macos-system-vpn Specification

## Purpose

Define the CLI-managed system tunnel, privileged helper, dual-stack forwarding and restoration of owned network state. [Platform acceptance](../macos-platform-acceptance/spec.md) defines the evidence needed for release.

## Requirements

### Requirement: Install and remove the privileged helper explicitly

Moth SHALL support terminal-only setup from Homebrew, GitHub Release archives and Cargo source builds. Installing the CLI alone SHALL leave system networking and services untouched. Administrator-approved setup SHALL install a protected, version-compatible helper and authorize the enrolling user. Normal tunnel connections SHALL run without interactive elevation.

#### Scenario: First setup, repeated setup and denial

- **WHEN** the user runs `moth tunnel setup` twice and grants the necessary approval
- **THEN** one compatible service exists, its executable and launch configuration are protected from user writes, and networking retains its baseline.
- **WHEN** the user declines installation or an upgrade is interrupted
- **THEN** Moth reports the outcome and preserves or recovers a consistent installation; the existing proxy commands remain usable.

#### Scenario: Remove the helper

- **WHEN** the user runs `moth tunnel uninstall` with administrative approval
- **THEN** Moth drains any owned session, unregisters the service and removes its installed files while preserving saved profiles and unrelated network state. An incomplete release is reported and can be retried.

### Requirement: Activate a pinned profile from the CLI

`moth tunnel up PROFILE` SHALL start a generation for an authorized user with a compatible helper and engine. Readiness SHALL require a usable dual-stack forwarding path and tunnel resolver. `moth up PROFILE` SHALL continue to select proxy mode.

#### Scenario: Start, detach and stop

- **WHEN** the user starts a supported saved profile and the CLI exits after reporting readiness
- **THEN** forwarding continues under daemon and helper ownership until `moth tunnel down`, `moth daemon down` or a lifecycle failure releases it.
- **WHEN** the helper is missing or incompatible, the profile cannot be used, or a different session owns the resources
- **THEN** the request fails with a sanitized reason and corrective action, preserving the serving session.

#### Scenario: Reject a request outside the authority boundary

- **WHEN** an unauthorized client requests activation or an authorized client requests mutation outside its tunnel generation
- **THEN** the helper denies the request without handing out a descriptor or modifying network state. Successful sessions run Moth's daemon and Xray as the ordinary user.

#### Scenario: Isolate the packet process descriptor

- **WHEN** the admitted daemon starts engine checks, an unrelated child and the tunnel packet process
- **THEN** only the packet process inherits the tunnel descriptor and its environment names the mapped child descriptor. A failed launch releases temporary daemon copies and reports outstanding helper ownership until cleanup completes.

#### Scenario: Commit only for the live session

- **WHEN** a cancelled session or a different connection of the same enrolled user requests descriptor handoff or route commit for the active session
- **THEN** the helper rejects the request and preserves the active session's network state.
- **WHEN** the owning session commits after verifying the outer path but a post-commit forwarding or resolver probe fails
- **THEN** readiness stays false and bounded recovery or cleanup begins.

#### Scenario: Stop the daemon while forwarding

- **WHEN** the user requests daemon shutdown during an active tunnel
- **THEN** success requires confirmed release of owned tunnel resources and restoration of owned network changes. The helper stays installed.

### Requirement: Forward Internet traffic and system DNS through the selected outbound

The tunnel SHALL carry IPv4 and IPv6 TCP and UDP and system DNS, drop unsupported payloads, and isolate the engine's outer connection. While reporting a ready tunnel, Moth SHALL prevent direct application fallback.

#### Scenario: Independent observation of the full tunnel

- **WHEN** clients without proxy settings send labelled TCP and UDP over both address families and issue an uncached system DNS lookup
- **THEN** controlled peers observe the selected egress and resolver, and a physical-interface capture shows the engine transport and no direct test payload or DNS lookup. A disconnected control establishes the baseline.

### Requirement: Recover and release owned network state

Moth SHALL invalidate readiness on forwarding loss, bound recovery and cleanup, and preserve concurrent changes by other network owners.

#### Scenario: Interrupt startup or change the underlying network

- **WHEN** setup is cancelled after partial acquisition, the engine or helper exits, or the active network changes
- **THEN** stale callbacks cannot revive the generation. Moth either verifies recovery within its deadline or reports disconnection and outstanding cleanup, with no direct test traffic while reporting ready.

#### Scenario: Retry release after a concurrent network change

- **WHEN** a third party changes a route or resolver during a session and the user disconnects or retries partial cleanup
- **THEN** Moth releases only its remaining descriptors, processes, routes and DNS settings. Independent lookups and traffic confirm ordinary connectivity and the third party's newer settings.

### Requirement: Qualify the isolated test network before full routing

The single-route qualification record SHALL identify the macOS build, architecture, engine binary, tested operations and privileges. The rig SHALL provide an ordinary dual-stack path to a controlled peer and an independently accessible console.

#### Scenario: Recover the isolated peer link from the console

- **GIVEN** a disposable Mac with a restorable configuration, an out-of-band console and a controlled peer reachable over both address families
- **WHEN** the operator interrupts the test link after the peer and ordinary-user client have correlated fresh IPv4 and IPv6 receipts
- **THEN** both probes fail, the operator can inspect the Mac and acknowledge a fresh challenge from the independent console while both paths are down, and the operator can restore the link from that console.
- **THEN** fresh receipts for both families and matching interface, route and resolver inventories confirm restoration. Retain the client log, peer log, console transcript and deadlines with the measurement. Until all three observations are available the rig remains unqualified.

### Requirement: Confirm system tunnel inactivity across runtimes

A tunnel down request without a local session SHALL require evidence that no system lease or unresolved restoration remains before reporting disconnection.

#### Scenario: Another runtime holds the tunnel

- **WHEN** the enrolled user runs tunnel down in a second runtime while the first is connected
- **THEN** the command fails without changing the first session or claiming disconnection.

#### Scenario: Restoration is incomplete or cannot be queried

- **WHEN** a helper responds to version checks but cannot confirm an idle lease and completed restoration
- **THEN** the command fails within the request deadline and provides sanitized recovery guidance.

### Requirement: Reconcile interrupted helper removal

Approved setup SHALL distinguish a compatible service closed to new sessions from one operating normally.

#### Scenario: Removal stops after admission closes

- **WHEN** uninstall is interrupted after drain and before service removal and the user repeats setup with the same build
- **THEN** setup restores admission or reports a bounded actionable failure while preserving unrelated state
- **AND** after successful setup the enrolled user can activate and release a tunnel without reinstalling.
