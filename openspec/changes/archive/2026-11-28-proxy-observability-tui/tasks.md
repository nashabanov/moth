# Tasks

Follow TDD for each observable change. Run the failing contract before implementing the smallest passing change.

## 1. HTTP proxy startup

- [x] 1.1 Add config-reader and profile round-trip tests for a single loopback HTTP inbound. Reject mixed listeners, wildcard binds and unsupported authentication. Preserve SOCKS and generated-link fixtures.
- [x] 1.2 Capture a deterministic local HTTP challenge against Xray 26.11.9 with the outbound unavailable. Implement typed endpoint dispatch and reuse the existing attribution, deadline and cleanup paths. Exercise a foreign listener, malformed response and down during a probe.
- [x] 1.3 Demonstrate plain HTTP forwarding and HTTPS CONNECT through a controlled peer. Verify readiness evidence, session replacement and port release for file and saved-profile starts.

## 2. Reachability and latency

- [x] 2.1 Drive the check state with deterministic generation events, including overlap, timeout, stop, switch and late completion. Test that a failed check leaves a locally ready generation connected.
- [x] 2.2 Implement explicit origin validation and a bounded proxied request for both inbound protocols. Use a private test CA and local fixtures for success, certificate failure, redirect, unreachable destination and total timeout. Verify the proxy saw the request and no direct fallback occurred.
- [x] 2.3 Add versioned check and observation frames, human and JSON CLI output, old-daemon rejection and legacy status goldens. Test redaction, fast observation during a check and client loss after command acceptance.

## 3. Traffic statistics

- [x] 3.1 Record an unprivileged macOS counter experiment with a controlled transfer, idle interval, closing sockets and unrelated process traffic. Verify units, lifetime and attribution before selecting the sampler.
- [x] 3.2 Add deterministic sample tests for zero, discontinuity, stale generation and missing process. Implement bounded collection and immutable snapshot publication. Verify helpers are reaped on timeout, stop, switch and shutdown.
- [x] 3.3 Confirm observable RX/TX increases through the live proxy and fresh counters after replacement. Exercise unavailable statistics with an otherwise healthy session.

## 4. Terminal client and acceptance

- [x] 4.1 Test the presentation model and terminal rendering against synthetic snapshots covering offline, ready, stale, failed cleanup and narrow screen sizes. Add keyboard navigation and bounded refresh.
- [x] 4.2 Wire profile start, switch, stop and quit through shared client APIs. Test stale selection, conflict, uncertain reply, lost daemon and external changes. Verify terminal restoration and session survival in a pseudo-terminal.
- [x] 4.3 Run an independent CLI and TUI against the same daemon through HTTP startup, transfer, check, switch and down. Document commands, byte accounting, timing semantics, compatibility and cleanup evidence. Run formatting, Clippy, locked build, baseline tests and installed-engine tests.
