# Tasks

## 1. Qualify the proposed packet path (unverified)

- [ ] 1.1 Prepare an isolated dual-stack Mac with a restorable baseline, independent console, signing identity and provider entitlement, controlled Xray peer, TCP/UDP origins and DNS resolver. Record versions, fixture commands, capture points and deadlines.
- [ ] 1.2 Prototype a cold start from System Settings through a signed provider and an unprivileged external Xray. Verify authenticated handoff, packet transfer in both directions, engine transport isolation and verified teardown. Record limitations against the macOS platform acceptance spec before choosing bridge dependencies.

## 2. Implement enrollment and session ownership after feasibility review

- [ ] 2.1 Start each behavior with a failing contract test. Implement profile selection, consent, repeat enrollment, denied setup and removal with synthetic preferences. Verify credentials stay out of preferences and diagnostics.
- [ ] 2.2 Test and implement provider activation against a pinned profile, daemon conflict handling and VPN-specific engine preflight. Preserve proxy-mode input validation and existing wire compatibility.
- [ ] 2.3 Drive connect, timeout, cancellation, engine exit, late callbacks and cleanup retry with deterministic event sequences. Integrate the signed provider and expose the resulting lifecycle in System Settings.
- [ ] 2.4 Integrate the qualified packet bridge, dual-stack routes and tunnel resolver. Exercise TCP, UDP, unsupported traffic and interrupted forwarding against synthetic endpoints. Run cargo fmt --check, cargo build --locked and cargo test --locked.

## 3. Verify the installed experience (unverified)

- [ ] 3.1 Install and enroll from a clean baseline. Close the setup client, connect from System Settings and send unique IPv4/IPv6 TCP and UDP probes and an uncached system DNS query. Compare controlled peer receipts with physical-interface captures and a disconnected control.
- [ ] 3.2 Interrupt startup, terminate the engine and switch the underlying network during active probes. Verify bounded status transitions, absence of direct fallback while connected and cleanup after disconnect or removal. Preserve concurrent third-party settings and verify ordinary connectivity after teardown.
- [ ] 3.3 Record tested combinations, platform exceptions and restoration evidence. Document enrollment, connection, removal, supported profiles and recovery for combinations that pass.
