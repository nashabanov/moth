# daemon-control Specification

## Purpose

Define how local clients of one macOS user share a daemon, inspect status and drain accepted work. [Connection lifecycle](../connection-lifecycle/spec.md) defines the underlying proxy transitions.

## Requirements

### Requirement: On-demand daemon

The first valid activation or verification SHALL start an independent user daemon when its endpoint is absent. Concurrent requests SHALL converge on one owner. Session commands `moth status` and `moth down` SHALL only contact an existing daemon. The installation SHALL omit login registration.

#### Scenario: Concurrent first use

- **WHEN** two clients submit equivalent starts against an absent endpoint
- **THEN** both observe one locally ready generation and one owner.

#### Scenario: Daemon unavailable

- **WHEN** `moth status` or `moth down` cannot reach the daemon
- **THEN** return nonzero with sanitized guidance without starting a process. Offline log reads remain available.

#### Scenario: Reconnect after explicit shutdown

- **WHEN** a user confirms a current profile in `moth up` or runs `moth up NAME` with a valid profile after daemon shutdown
- **THEN** Moth automatically starts the daemon and waits for verified session readiness before reporting success.

#### Scenario: No activation submitted

- **WHEN** the daemon is absent and the user cancels the picker or supplies an unknown profile
- **THEN** the daemon remains absent.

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

### Requirement: Own verification independently

The daemon SHALL admit at most one concurrent verification, preserve independent status access and give down priority over pending activation, switching and verification. It SHALL bind cancellation to an admitted attempt and retain ownership after client loss.

#### Scenario: Down races temporary child acquisition

- **WHEN** another client sends down while verification is acquiring a temporary child
- **THEN** prevent new acquisitions, account for and reap late resources, drain any primary session and report success only after both owners confirm cleanup.

#### Scenario: Interrupted cleanup

- **WHEN** the daemon cannot confirm release before the cleanup deadline
- **THEN** report remaining kinds, keep status and down available, reject new conflicting work and retry outstanding release on explicit down. Daemon shutdown obeys the same drain rule.

### Requirement: Start the daemon independently

`moth daemon up` SHALL ensure one compatible daemon is accepting work within the startup deadline without requiring a profile or changing any session.

#### Scenario: Start without profiles

- **WHEN** two clients request daemon startup with no daemon or saved profiles
- **THEN** both succeed against one independent owner and a later status reports Disconnected.

#### Scenario: Reuse an active daemon

- **WHEN** daemon up runs during an active session
- **THEN** it succeeds with the same daemon, profile revision and session generation.

### Requirement: Stop the daemon explicitly

`moth daemon down` SHALL contact only an existing daemon, reject new work once shutdown is admitted, settle accepted work and confirm cleanup and endpoint release before reporting success. The daemon SHALL then exit. Client loss SHALL leave accepted shutdown in progress.

#### Scenario: Already stopped

- **WHEN** daemon down confirms absence of both endpoint and owner
- **THEN** it succeeds without launching a process.

#### Scenario: Concurrent shutdown during activation or verification

- **WHEN** shutdown is accepted while activation, switching or verification is in progress and another client joins the shutdown
- **THEN** the daemon cancels pending work, settles late acquisitions and releases the active session once before confirming completion to both clients.

#### Scenario: Cleanup remains outstanding

- **WHEN** shutdown cannot confirm cleanup by the deadline
- **THEN** the command exits 1 with sanitized recovery guidance and the owner remains available for status and cleanup retry while refusing new work.

#### Scenario: Uncertain daemon state

- **WHEN** either daemon command encounters an unsafe, persistently refusing or incompatible endpoint, or loses the completion reply
- **THEN** it fails within a bounded wait with actionable sanitized guidance, preserves unrelated resources and never replays a mutation or launches a replacement.

#### Scenario: Stop a connected proxy

- **WHEN** a user runs `moth daemon down` with a connected proxy
- **THEN** the proxy listener and engine are released before shutdown succeeds and a subsequent `moth status` reports the daemon unavailable unless another client started it.

### Requirement: Read retained profile measurements

A verified local client SHALL be able to read retained successful verification durations and original completion times by profile ID and revision through a bounded passive request. Reads SHALL leave the daemon lifecycle, running verification and public status output unchanged.

#### Scenario: Another client measured two revisions

- **WHEN** a new client reads after successful checks of A and B while a third check runs
- **THEN** it receives both retained results with their original times and no probe starts or stops.

#### Scenario: Replacement or missing measurement

- **WHEN** a revision has only failed attempts or its last success has expired from retention
- **THEN** no latency is attributed to it, including from earlier revisions of the same name.

### Requirement: Proxy cleanup after loss of daemon control

A serving or starting proxy SHALL retain an accountable process owner capable of bounded cancellation and release when the user daemon exits abruptly. Losing an ordinary client SHALL leave accepted work under daemon control.

#### Scenario: Daemon exits during preflight, service or drain

- **WHEN** the daemon dies with a validator, active proxy or stopping engine
- **THEN** the surviving owner cancels pending work, reaps its own processes and releases its private snapshot when still identifiable.
- **AND** a refused control socket remains untouched by clients. No client infers service state from a stale endpoint or reconnects automatically.

### Requirement: Preserve evidence after session worker loss

The daemon SHALL invalidate readiness on unexpected worker loss, retain unconfirmed ownership and withhold successful cleanup from commands and history until release is verified for that generation.

#### Scenario: Worker disappears while an engine survives

- **WHEN** a proxy or tunnel worker dies during startup, service or drain and its engine still holds a resource
- **THEN** status shows outstanding ownership, conflicting starts fail and shutdown cannot succeed
- **AND** if the cleanup deadline expires, the client receives a failure with recovery guidance and the daemon remains available for status and retry.

#### Scenario: Retry after partial release

- **WHEN** the user retries down after losing the worker
- **THEN** Moth reconciles remaining resources within the cleanup deadline and reports success only after confirming release
- **AND** an unrelated process or a late event from another generation cannot authorize release.

### Requirement: Preserve crash diagnostics for a matching lock record

Passive clients SHALL distinguish an absent endpoint from a verified refusing socket even when an unlocked daemon record identifies that socket.

#### Scenario: Daemon dies leaving its socket and record

- **WHEN** status in JSON mode or down encounters that pair
- **THEN** it exits nonzero with unknown state and inspection guidance on stderr, emits no snapshot and leaves both entries untouched.
