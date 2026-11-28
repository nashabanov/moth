# Tasks

Use TDD for each observable behavior. Confirm the expected failure before implementing it.

## 1. Preserve controller ownership across requests

- [x] 1.1 Start with an in-process daemon host and a suspended fixture startup. Disconnect the first requester after acceptance, complete readiness and assert that another requester sees the same generation and can drain it.
- [x] 1.2 Dispatch concurrent requests through the existing controller. Check equivalent starts, conflict on changed bytes or directory, status during a pending operation and joined down replies.

## 2. Implement the local protocol

- [x] 2.1 Round-trip v1 request headers, binary up payloads and typed replies over paired Unix streams. Test short reads, truncated payloads, oversized lengths, version mismatch and frame deadlines before dispatch.
- [x] 2.2 Golden-test JSON status for idle, ready and failed cleanup, including timestamp units and stable error codes. Check stdout and diagnostics with synthetic secret markers.
- [x] 2.3 Bound concurrent handlers and join or cancel each on disconnect, deadline or shutdown. Fill the handler slots with incomplete frames and verify a fresh client succeeds after their deadlines.

## 3. Start a single daemon on demand

- [x] 3.1 Bind an owner-only endpoint under the exclusive lock and verify peer identity on both ends. In isolated runtime directories, test permissions, refused peer credentials, duplicate owners, unsafe paths and preservation of foreign entries.
- [x] 3.2 Launch the internal daemon from up with independent session and standard streams. Race two first-use clients and assert one controller, one ready generation and one session child. Verify status and down against a missing socket leave the runtime idle.
- [x] 3.3 Test interrupted bootstrap, bounded retries and lost replies. Verify the client never automatically resends a submitted mutation and that the daemon survives terminal/client exit.

## 4. Deliver CLI commands and orderly shutdown

- [x] 4.1 Route up, status, status --json and down through IPC. Run separate CLI processes from different directories. Change the original config after submission and verify the accepted bytes and directory reach the existing engine validation path.
- [x] 4.2 Gate new starts during daemon termination. Exercise a signal during spawn, inject partial cleanup failure and retry down. Verify the endpoint remains usable for recovery and is released only after confirmed cleanup.
- [x] 4.3 Migrate the foreground process fixtures to the new command semantics, retaining readiness attribution, escalation, redaction and file cleanup coverage. Update the README with first-use bootstrap, JSON output, explicit down and migration from signal-driven up.
- [x] 4.4 Run formatting, Clippy, locked build and baseline tests on macOS. Run the existing separately selected installed-Xray contract through the daemon with both VLESS and Trojan and confirm all fixture processes and sockets are released.
