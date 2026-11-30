# Implementation and acceptance tasks

## 1. Qualify a single route first (unverified)

- [ ] 1.1 Prepare a disposable dual-stack Mac, independent console, restorable baseline and controlled echo peer. Record OS/build, architecture, Xray identity, fixture commands, capture points and deadlines. Measure minimum authority for each acquisition and release.
- [ ] 1.2 Prototype a narrowly authorized helper opening one utun and passing the descriptor to ordinary-user Xray. Verify UID, selected host route and a unique peer echo, then repeat without the route. Reject an unauthorized client and an out-of-scope request.
- [ ] 1.3 Interrupt after each acquisition and force engine/helper exit. Independently inventory processes, descriptors, interfaces, routes and DNS and verify baseline delivery. Record measured results or the unmet acceptance criteria before proceeding to full routing.

## 2. Build the CLI and service lifecycle

- [ ] 2.1 Start with failing public contracts for tunnel setup/up PROFILE/down/uninstall and existing proxy commands. Cover missing helper, declined authorization, conflicting session, invalid pin and version mismatch. Preserve sanitized guidance and exit semantics.
- [ ] 2.2 Implement protected installation and launchd registration, enrolled-user authentication, restricted operations, compatible upgrade/rollback and removal. Test user-writable or substituted paths, interrupted installs and repeated setup/uninstall.
- [ ] 2.3 Drive activation, descriptor handoff, cancellation, deadlines, stale replies, daemon/helper restart and partial cleanup with deterministic event sequences before implementation. Integrate generation ownership, pinned user-mode Xray and tunnel-specific preflight within workspace boundaries.

## 3. Qualify full-tunnel behavior (unverified)

- [ ] 3.1 Implement dual-stack routes, tunnel DNS and isolated outer transport. Verify IPv4/IPv6 TCP and UDP, uncached system DNS, unsupported traffic and absence of direct fallback with labelled receipts, physical-interface capture and disconnected controls. Check application traffic to the peer address.
- [ ] 3.2 Exercise CLI detach, down during startup, Xray termination, helper crash, Wi-Fi/gateway changes and concurrent route/DNS edits. Verify bounded recovery or disconnect, repeatable cleanup, preserved third-party settings and normal connectivity afterward.

## 4. Deliver the qualified CLI

- [ ] 4.1 Package Homebrew first, with a compatible external Xray and explicit helper setup. Provide architecture-labelled GitHub Release archives, checksums and locked Cargo source installation of both executables. Document Xray prerequisites, administrator approval and qualified OS/engine combinations.
- [ ] 4.2 Exercise fresh install, setup, ordinary-user connect/disconnect, upgrade, interrupted upgrade and uninstall for each channel on a recoverable Mac. Verify removal of the protected service before package removal and continued proxy-mode operation without helper setup.
- [ ] 4.3 Run cargo fmt --check, cargo build --locked, cargo test --locked, the workspace boundary check and strict OpenSpec validation. Keep privileged trials separate from baseline tests and identify any unverified combinations in the release evidence.
