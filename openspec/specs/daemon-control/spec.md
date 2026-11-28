# daemon-control Specification

## Purpose

Allow independent local clients of one macOS user to start, observe and drain a shared session after the initiating CLI exits.

## Requirements

### Requirement: On-demand daemon
The first valid up request SHALL start an independent user daemon when its endpoint is absent. Concurrent starts SHALL converge on one controller per user endpoint. Status and down SHALL only contact an existing daemon. The installation SHALL omit login registration.

#### Scenario: Concurrent first use
- **WHEN** two clients issue equivalent up requests against an absent endpoint
- **THEN** they obtain the same locally ready generation and only one daemon supervises a session child.

#### Scenario: Daemon unavailable
- **WHEN** status or down cannot reach a daemon
- **THEN** the CLI exits nonzero with a sanitized availability error and starts no process.

### Requirement: Client-independent ownership
The daemon SHALL retain ownership of accepted operations, their resources and cleanup after client disconnection. Up SHALL succeed at verified readiness. Down SHALL succeed only after all accepted work settles and cleanup is confirmed.

#### Scenario: Client disappears during startup
- **WHEN** the daemon accepts up and the requesting client disconnects before readiness
- **THEN** startup continues and a fresh client can observe that generation and stop it.

#### Scenario: Separate CLI invocations
- **WHEN** up succeeds and exits, a second client queries status and a third sends down
- **THEN** status reports the ready generation, down waits for cleanup and a later status reports Disconnected.

### Requirement: Script-visible status
A successful status --json SHALL emit a single versioned JSON snapshot and exit zero for every observed phase, including Failed. It SHALL expose generation, phase, process state, local readiness time, end-to-end evidence, failure and outstanding ownership. Transport and authorization failures SHALL produce a nonzero exit and a sanitized diagnostic.

#### Scenario: Inspect a partial cleanup
- **WHEN** a script queries a reachable daemon after a failed release
- **THEN** its JSON identifies Failed, the cleanup failure and outstanding kinds and excludes user paths, config contents and engine output.

### Requirement: Private bounded local endpoint
The daemon SHALL accept complete supported requests only from the owning user through a private Unix domain socket. Invalid, oversized, incomplete or incompatible frames SHALL have bounded resource use and leave the lifecycle state intact. Clients SHALL verify the endpoint before submitting a request.

#### Scenario: Invalid request
- **WHEN** a peer submits an unsupported protocol version or fails to complete a frame within its deadline
- **THEN** the daemon closes that exchange without dispatching a command and remains available to other clients.

#### Scenario: Occupied or unsafe endpoint
- **WHEN** endpoint ownership cannot be established or an unexpected file occupies the socket path
- **THEN** the CLI fails within the startup deadline and preserves the existing entry.

### Requirement: Daemon shutdown
On orderly termination the daemon SHALL reject new up requests, drain the controller and release its endpoint after session cleanup. Incomplete cleanup SHALL preserve the accountable owner and permit status and down for recovery.

#### Scenario: Termination during startup
- **WHEN** the daemon receives a termination signal after accepting up
- **THEN** startup is cancelled, late acquisitions are settled and successful daemon exit requires confirmed cleanup of its session and socket.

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
