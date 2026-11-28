## ADDED Requirements

### Requirement: Diagnose interrupted daemon control

When a verified socket entry refuses a connection, the CLI SHALL identify the unreachable daemon control socket, state that the proxy state is unknown, and direct the user to inspect the runtime endpoint before an explicit retry. The client SHALL preserve resources whose ownership it cannot establish.

#### Scenario: Control socket survives a daemon crash

- **WHEN** status, down or up encounters a persistent connection refusal at the private daemon socket
- **THEN** the command exits nonzero within its existing connection deadline and writes sanitized guidance to stderr. Status in JSON mode emits no session snapshot. The socket, listener and surviving processes remain intact.

#### Scenario: Endpoint is unsafe

- **WHEN** the socket path or peer fails an ownership, type or permission check
- **THEN** the client reports an unsafe endpoint, preserves the entry and sends no request.

#### Scenario: Recovery verified by a fresh client

- **WHEN** the accountable operator resolves the verified resource conflicts and explicitly retries up with valid input
- **THEN** up uses the ordinary readiness checks and a separate status request can confirm the connected generation.
