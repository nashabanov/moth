# Tasks

## 1. Explicit startup

- [x] 1.1 Add a failing tests/daemon_cli.rs case for startup without profiles and confirm the missing command causes the failure.
- [x] 1.2 Add the public daemon parser in src/main.rs, preserve __daemon and implement bounded readiness negotiation in moth-transport and moth-daemon using the existing launcher.
- [x] 1.3 Test concurrent first use, active session reuse, invalid actions, unsafe endpoints and old peers. Run each new contract before implementing missing behavior.

## 2. Graceful shutdown

- [x] 2.1 Write and run failing deterministic tests for shutdown admission, concurrent waiters, client loss, late acquisitions, failed cleanup and retry. Include synthetic tunnel and verification ownership.
- [x] 2.2 Route verified shutdown requests and signals through one listener-owned drain. Reject new work, retain recovery access and bound pending callers.
- [x] 2.3 Test completion ordering, lock contention, unlink failure, timeout and lost replies before implementing bounded completion after endpoint release without replay.
- [x] 2.4 Wire daemon down to the existing owner only. Verify confirmed absence succeeds, interruptions detach and errors give sanitized recovery steps.

## 3. End-to-end verification

- [x] 3.1 Extend tests/foreground.rs and picker coverage with synthetic sessions. Verify ordinary down leaves the daemon running, daemon down releases the engine and socket, and named or confirmed interactive up restarts it. Check cancellation leaves it absent.
- [x] 3.2 Update CLI help and README command, upgrade and recovery guidance, including incompatible daemon handling and the distinction between disconnect and shutdown.
- [x] 3.3 Run cargo fmt --check, cargo build --locked and cargo test --locked. Keep privileged platform trials separate.
