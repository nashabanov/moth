# Architecture

One user daemon serializes connection changes. The CLI, terminal dashboard and
menu bar share the same session. Closing a client leaves accepted work with the daemon.

## From a saved name to a listener

1. The editor publishes a complete [catalog](profiles.md). A revision captures
   validated input and its execution context. Later edits leave a running revision intact.
2. The client submits an explicit selection over a verified local Unix socket.
   The daemon preflights a switch before draining the old session. Once the old
   session has drained, a failed launch can leave the user disconnected.
3. A proxy worker owns the external Xray process. Startup checks the pinned engine,
   the listener owner and the expected protocol. The worker releases the temporary
   launch configuration before reporting readiness.
4. Clients can read status without starting a check. An explicit [ping](diagnostics.md)
   uses a matching ready proxy or a temporary listener for another revision.

## Ownership and failure

| Owner | Responsibility | On interruption |
| --- | --- | --- |
| User daemon | Admit work, serialize switches and publish session state. | An interrupted client can query status again. Shutdown waits for accepted work and cleanup. |
| Proxy worker | Supervise Xray and release its session resources. | Loss of daemon control triggers bounded cleanup. Simultaneous process loss can require [operator recovery](troubleshooting.md). |
| Enrolled tunnel helper | Apply and restore owned privileged network changes. | Preserve conflicting external state. Inspect incomplete cleanup before retrying. |

The [system tunnel](system-tunnel.md) uses the same daemon but has additional
readiness checks for routes, DNS and HTTPS over IPv4 and IPv6. Enrollment survives
a daemon shutdown.

## Implementation boundaries

The Rust lifecycle model consumes events. Adapters perform process, clock and
network operations. See the [specification index](../openspec/specs/README.md)
for test entry points and the [product baseline](baseline.md) for scope.

## Architectural decisions

| Decision | What it explains |
| --- | --- |
| [0001 · Rust](../openspec/adr/0001-rust-as-the-implementation-language.md) | Choice of implementation language |
| [0002 · External Xray](../openspec/adr/0002-xray-as-an-external-managed-process.md) | Why Moth supervises a separate engine process |
| [0003 · Shared daemon](../openspec/adr/0003-daemon-oriented-architecture.md) | Why a session can outlive its clients |
| [0004 · macOS first](../openspec/adr/0004-macos-first-platform-strategy.md) | Initial platform scope |
| [0005 · Workspace boundaries](../openspec/adr/0005-workspace-boundaries.md) | Crate responsibilities and allowed dependencies |
