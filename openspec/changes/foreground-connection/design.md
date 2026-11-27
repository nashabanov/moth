# Connection controller design

## Context and boundaries

The proposed foreground host maps `up --config PATH` to start, prints state changes and maps interrupt or termination signals to down. Status is a controller query available in-process. Separate shell invocations of status and down arrive with the daemon milestone. The daemon then owns the same controller, child and cleanup obligations throughout its lifetime. Each CLI sends a command over a Unix domain socket and can exit after its reply. Losing an IPC client releases only its request waiter.

## Domain model and public contracts

One controller owns at most one session generation. Start reads trusted self-contained JSON once and uses identical bytes and configuration context for validation and launch. The proposed subset has one explicit unauthenticated loopback SOCKS inbound, no external file references and no system networking effects. Reject ambiguous or unsupported inputs explicitly. Resolve Xray via PATH once per attempt and reuse its absolute path.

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

Same-input up during startup joins the result, and while connected returns current status. Compare accepted bytes and execution context privately. Other up requests conflict while active or draining. Failed with outstanding ownership rejects up. Concurrent down requests join one drain. A superseded up returns Cancelled. Late probe events cannot publish readiness. Late resource-bearing events must be settled by their original owner before generation retirement. A lost waiter cannot cancel accepted work.

## Failure and recovery

Use bounded discovery/version, validation, readiness and shutdown stages. Distinguish missing binary, unsupported version, invalid config, spawn failure, endpoint conflict, probe timeout, unexpected exit, cancellation, busy and incomplete cleanup. Preserve stage, safe cause and retry eligibility. On shutdown cancel probes, settle in-flight spawn, request child termination, escalate after a grace deadline, reap and join tasks, then remove owned temporary files. A failed wait or removal leaves an obligation. Retry through down. Never signal by an unverified PID.

A TCP accept alone is insufficient. Require SOCKS5 no-auth selection, a live current child and evidence tying the listener to that child. Fail closed on uncertain attribution. Prechecking a free port alone leaves a bind race. Validate a macOS attribution mechanism before accepting readiness. Unexpected exit wins over any queued success once observed. Relaunch requires explicit up. Abrupt supervisor death can orphan resources. Foreground mode makes no crash-restoration guarantee across launches. Report occupied endpoints without claiming or killing their owners. Daemon restart needs a separately reviewed ownership reconciliation design.

## Acceptance and tests

Run transition-table tests with a fake clock and permuted command, exit and probe events. Assert empty ownership at every Disconnected snapshot and one child per generation. Use a fixture subprocess to delay bind, stall validation, reject SOCKS, exit early, ignore termination and produce large output. Inject release failure and retry. Check sanitized status, no zombies, no leaked files and bounded responses. Race a foreign listener against startup and reject false readiness.

Contract-test every supported real engine on macOS with synthetic loopback JSON. Cover version, validation, local negotiation and teardown with no remote credentials. Keep this suite separately runnable when Xray is installed. Add golden tests for generated JSON when configuration generation first lands. The slice consumes existing JSON.
