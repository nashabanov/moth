# Connection controller design

## Context and boundaries

The proposed foreground host maps `up --config PATH` to start, prints state changes and maps interrupt or termination signals to down. Status is a controller query available in-process. Separate shell invocations of status and down arrive with the daemon milestone. The daemon then owns the same controller, child and cleanup obligations throughout its lifetime. Each CLI sends a command over a Unix domain socket and can exit after its reply. Losing an IPC client releases only its request waiter.

### Implementation boundaries for the foreground milestone

Keep one Cargo package. Organize Rust modules by responsibility and use the following dependency rules when reviewing implementation changes.

| Responsibility | Owns | Boundary |
|---|---|---|
| Foreground host | CLI arguments, signals, rendering and the lifetime of the controller | Submit commands and render sanitized snapshots. Route shutdown through Down and await its outcome. |
| Lifecycle model | Session identity, phase, readiness evidence and outstanding ownership | Compute the next state and requested effects from a command or observed event. Take timestamps as input. Keep Tokio, OS handles, filesystem access and Xray command construction outside the model. |
| Controller | Command serialization, generation allocation, waiters and the registry of generation-owned work | Apply model decisions, dispatch effects and route completions back to the model. Keep one accountable owner for each handle until release is confirmed. |
| Effect implementations | Config reads and snapshots, Xray commands, process I/O, clocks, SOCKS5 negotiation and macOS listener attribution | Run concrete operations on behalf of the controller. Return typed observations tagged with their generation. Publish session status only through the controller. |

For each operation that can outlive a command, record its owner, deadline, cancellation action and how completion or partial cleanup is observed. Keep handles and private configuration inside the effect and controller boundaries. Expose only the resource kinds and sanitized diagnostics required by the status contract. Add dependencies when a concrete operation needs them. Prefer safe Rust and document the necessity and safety invariants of any unsafe operation.

## Domain model and public contracts

One controller owns at most one session generation. Start reads trusted self-contained JSON once and uses identical bytes and configuration context for validation and launch. The proposed subset has one explicit unauthenticated loopback SOCKS inbound, one VLESS or Trojan outbound over raw TCP with inline client settings, no external file references and no system networking effects. Reject ambiguous or unsupported inputs explicitly. Resolve Xray via PATH once per attempt and reuse its absolute path.

Up(input) returns the generation's locally ready snapshot or a typed terminal startup error. Down() waits for confirmed cleanup or returns a cleanup error. Status() reads a consistent immutable snapshot even during effects. Expose generation, phase, last observed process state, local readiness, end-to-end evidence, sanitized error stage and outstanding resource kinds. Connected means verified local service at the recorded observation time. End-to-end remains untested throughout this slice.

A pure transition function consumes commands and generation-tagged effect results. The Tokio host serializes decisions. Process, probe and timer operations return events without blocking the owner. Use concrete Xray operations. The child handle, validation helper processes, probe tasks, streams and any private config snapshot belong to the generation. Register each acquisition before yielding control. Never delete user input. Drain or discard child output without copying raw diagnostics to logs.

## State transitions

| Current | Event and guard | Next | Action |
|---|---|---|---|
| Disconnected or Failed with empty ledger | up | Connecting | Allocate generation and validate |
| Connecting | Live child and successful attributable SOCKS negotiation | Connected | Publish local evidence |
| Connecting or Connected | down | Disconnecting | Cancel startup and drain |
| Connecting or Connected | Preflight error, deadline or unexpected exit | Disconnecting | Invalidate readiness and retain primary cause |
| Disconnecting | All work settled, empty ledger | Failed on primary error, otherwise Disconnected | Publish outcome |
| Disconnecting | Cleanup deadline or error | Failed | Retain ledger and secondary errors |
| Failed | down | Disconnecting | Retry outstanding releases or acknowledge cleared failure |
| Disconnected | down | Disconnected | Succeed immediately |

Same-input up during startup joins the result, and while connected returns current status. Compare accepted bytes and execution context privately. Other up requests conflict while active or draining. Failed with outstanding ownership rejects up. Concurrent down requests join one drain. When Down is accepted during Connecting, the same controller decision publishes Disconnecting and resolves all pending Up waiters with Cancelled. Down waiters remain pending during cleanup. An in-flight spawn remains an obligation even before a child handle exists. If it completes with a child during the drain, the generation owns termination and reaping. A cleanup deadline may resolve Down with an error while ownership continues. Late probe events cannot publish readiness. Late resource-bearing events must be settled by their original owner before generation retirement. A lost waiter cannot cancel accepted work.

## Failure and recovery

Use bounded discovery/version, validation, readiness and shutdown stages. Distinguish missing binary, unsupported version, invalid config, spawn failure, endpoint conflict, probe timeout, unexpected exit, cancellation, busy and incomplete cleanup. Preserve stage, safe cause and retry eligibility. On shutdown cancel probes, settle in-flight spawn, request child termination, escalate after a grace deadline, reap and join tasks, then remove owned temporary files. A failed wait or removal leaves an obligation. Retry through down. Never signal by an unverified PID.

A TCP accept alone is insufficient. Require SOCKS5 no-auth selection, a live current child and evidence tying the listener to that child. Fail closed on uncertain attribution. Prechecking a free port alone leaves a bind race. Validate a macOS attribution mechanism before accepting readiness. Unexpected exit wins over any queued success once observed. Relaunch requires explicit up. Abrupt supervisor death can orphan resources. Foreground mode makes no crash-restoration guarantee across launches. Report occupied endpoints without claiming or killing their owners. Daemon restart needs a separately reviewed ownership reconciliation design.

### Foreground operation budgets

| Work owned by the generation | Deadline | Cancellation and evidence of release |
|---|---|---|
| Input read and executable discovery | 5 s | Accept regular files only. Stop dispatch, settle outstanding reads and close descriptors. |
| Version and validation helpers | 5 s each | Terminate and reap the exact helper, close its pipes and join output readers. |
| Pending spawn and readiness | 10 s total | Retain the spawn obligation until a handle or failure arrives. Cancel probe and close its stream. A late handle enters the same drain. |
| Session child | Until Down or observed exit | Request termination, allow 2 s grace, then kill through the owned handle and reap. |
| Probe, attribution helper and stream | Within readiness budget | Close the probe stream, settle the helper and join work before confirming release. |
| Private config snapshot, if created | Through final release | Remove only the generation's private file after process work settles. |
| Drain | 5 s per attempt | On expiry return incomplete cleanup with the outstanding kinds. Keep ownership and allow Down to retry. |

## Acceptance and tests

Run transition-table tests with a fake clock and permuted command, exit and probe events. Assert empty ownership at every Disconnected snapshot and one child per generation. Use a fixture subprocess to delay bind, stall validation, reject SOCKS, exit early, ignore termination and produce large output. Inject release failure and retry. Check sanitized status, no zombies, no leaked files and bounded responses. Race a foreign listener against startup and reject false readiness.

Contract-test every supported real engine on macOS with synthetic loopback JSON. Cover version, validation, local negotiation and teardown with no remote credentials. Keep this suite separately runnable when Xray is installed. Add golden tests for generated JSON when configuration generation first lands. The slice consumes existing JSON.

### Observed compatibility

On macOS 27.0.1 (arm64), Homebrew Xray 26.11.9 passed `version`, `run -test -config PATH` and `run -config PATH` with a synthetic SOCKS inbound and freedom outbound. The listener selected SOCKS5 no-auth and the child exited after SIGTERM. While the probe stream remained open, macOS lsof reported both the listener and the child's established server-side socket matching the exact probe address pair.

The foreground contract suite subsequently passed with both VLESS and Trojan synthetic outbounds on the same engine and OS. The tests exercise local service only and use SIGINT and SIGTERM to verify teardown.
