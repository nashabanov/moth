# User daemon design

## Context

Today `src/main.rs` reads the config, constructs `Controller::foreground()` and translates terminal signals into stop requests. Dropping the controller sends HostGone. Its start and stop methods already return independent reply receivers. The new long-lived host can reuse those semantics and the accepted connection-lifecycle specification.

## Goals / Non-Goals

One user, one local endpoint, one controller. The daemon remains available when idle after down. Session state is in memory. Login registration, automatic session restoration, orphan adoption and network-accessible IPC are outside this release.

## Decisions

### Start on demand

The CLI resolves the supplied config relative to its own working directory and checks the existing input subset before bootstrap. On up, first connect to the private endpoint. If absent, launch the current executable in an internal daemon mode with a detached session and independent standard streams. Give the daemon its own working directory. Closing the terminal or sending Ctrl-C to the requesting CLI must leave the daemon alive. Do not install a LaunchAgent. An unavailable status or down returns an error immediately.

Use a private per-user runtime directory, proposed as `moth` under the macOS per-user temporary directory, shared across invocations independently of the caller's current directory and shell TMPDIR. Inject an isolated directory in process tests. Verify owner, type, permissions and socket path length before use. Require directory mode 0700, socket mode 0600 and matching effective peer UID on both ends. Keep secrets out of daemon arguments, environment additions and diagnostics.

Acquire a nonblocking exclusive lock on a stable owner-only file before binding or creating a controller. Retain the lock file across daemon lifetimes to avoid splitting the lock across inodes. Competing bootstrap helpers exit on lock contention. Clients retry connection with bounded backoff for up to 5 s. Each client attempts at most one spawn and sends its command only after authentication. A live but incompatible daemon, an unsafe path or an ambiguous stale socket yields an actionable error. Preserve the entry for explicit inspection. Never signal a process found by name or recorded PID.

### Dispatch once, retain ownership

Separate CLI parsing and rendering, IPC framing, daemon bootstrap and the daemon request loop within the existing package. Use Clap for the CLI surface specified in the product baseline. The daemon owns the controller handle for its full lifetime. Each connection owns one request and its reply waiter. Dropping an accepted waiter releases the waiter only. Keep serving status and down while an up waits for the engine. EOF after submission makes the outcome unknown to the client. It can query status or explicitly reissue the command under existing duplicate-request semantics. Do not replay a mutation automatically.

For up, the client reuses `read_input` once and checks the supported subset before bootstrap. Send the accepted original bytes and canonical parent directory to the authenticated daemon. Encode native directory bytes losslessly in the header. The daemon validates the payload and reconstructs the existing Input, preserving equivalence and the exact bytes used for validation and launch even if the source changes. Treat request bodies as secret. Gate dispatch after payload receipt so an earlier connection cannot start a generation after shutdown begins.

### IPC and CLI output

Use one request and one reply per Unix stream. Encode request headers and replies as length-prefixed UTF-8 JSON. A four-byte unsigned big-endian length precedes each frame. Reject lengths above 64 KiB before allocating, unknown versions and unknown commands. The v1 header carries a version and command. For up only, include the canonical directory and the length of the raw config payload that immediately follows the header. Reject payloads over 1 MiB before allocation and require the complete payload within the request read deadline. Replies carry the version and either a snapshot or a typed sanitized error. Serde DTOs own the wire names independently of Rust Debug output. Cap concurrent connections at 32, use a 2 s absolute deadline per frame read/write and release every handler slot on exit. Bound response waits separately from frame reads (proposed 45 s for up, 10 s for down, 2 s for status).

`status --json` writes the snapshot with one trailing newline to stdout. A successful query exits zero even if the phase is failed. On query errors stdout is empty and stderr carries the diagnostic. Command failures exit 1 and invalid CLI usage exits 2. Successful up and down exit zero after their controller replies. For example, the initial idle snapshot is:

```json
{"version":1,"generation":0,"phase":"disconnected","process":"absent","ready_at_unix_ms":null,"end_to_end":"untested","failure":null,"cleanup_failed":false,"outstanding":[]}
```

Use lower snake case for enum values and resource kinds. A verified readiness time is integer Unix milliseconds. Generation numbers are scoped to a single daemon lifetime. Keep the primary failure and cleanup indicator separate. Human status renders these same observations.

### Drain and release

SIGTERM or SIGINT to the daemon closes admission for up and initiates controller down. During the drain, status remains queryable and down joins cleanup. A failed drain retains the controller, endpoint and ownership ledger. Another down or signal retries outstanding releases. After confirmed release, finish pending replies within the write deadline, cancel and join remaining handlers, unlink only the socket entry whose identity matches the one acquired at bind, then release the lock. Startup failure unwinds only resources acquired by that attempt.

## Risks / Trade-offs

- Concurrent first use can briefly launch multiple bootstrap processes. Lock acquisition precedes controller construction and endpoint publication.
- The daemon inherits the bootstrap environment for discovery of installed Xray. Document that changing a later client's PATH does not change the running daemon's engine search.
- Forced daemon death may leave a socket entry or external child. Report uncertain ownership. Recovery across daemon crashes remains a separate research gate.
- Incomplete frames can occupy handler slots. Enforce absolute deadlines and test that a released slot serves a fresh status request.

## Migration plan

Move existing foreground fixture coverage onto the daemon host and keep the pure controller tests. Update the README to show up returning to the shell, status --json and down. Scripts that formerly interrupted a long-running up must call down explicitly. To roll back, drain the session and orderly terminate the daemon before using the foreground binary.
