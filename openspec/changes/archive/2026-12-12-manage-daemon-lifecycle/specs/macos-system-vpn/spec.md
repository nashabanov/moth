## MODIFIED Requirements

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
