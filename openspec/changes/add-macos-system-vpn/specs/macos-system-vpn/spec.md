# CLI-managed macOS tunnel

## Purpose

Let a terminal user route application traffic and system DNS through a saved Moth profile on macOS and restore normal connectivity on disconnect.

## ADDED Requirements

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
- **THEN** forwarding continues under daemon and helper ownership until `moth tunnel down` or a lifecycle failure releases it.
- **WHEN** the helper is missing or incompatible, the profile cannot be used, or a different session owns the resources
- **THEN** the request fails with a sanitized reason and corrective action, preserving the serving session.

#### Scenario: Reject a request outside the authority boundary

- **WHEN** an unauthorized client requests activation or an authorized client requests mutation outside its tunnel generation
- **THEN** the helper denies the request without handing out a descriptor or modifying network state. Successful sessions run Moth's daemon and Xray as the ordinary user.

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
