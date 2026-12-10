# Implementation and acceptance tasks

## 0. Prepare and exercise unprivileged contracts

- [x] 0.1 Review the Xray 26.11.9 Darwin entry points and record the selected privilege boundary, descriptor ownership and route commit sequence in the design.
- [x] 0.2 Author the Darwin pipe handoff and child-exec fixture and parser-only contracts for the four tunnel commands. These sources are prepared for their first run.
- [x] 0.3 Run the isolated parser contracts and record the expected missing-command failure. Run the synthetic Darwin fixture as an ordinary user and record descriptor delivery, sibling isolation and denial results. Resolve fixture failures before attributing results to the product.
- [x] 0.4 Before implementing each effect, demonstrate its failing contract against the real adapter with synthetic resources. Exercise child-only descriptor inheritance through the production launcher, concurrent unrelated spawn, version/config probes, failed exec, cancellation and repeated drain. Observe child exit and parent FD counts after every attempt.
- [x] 0.5 Drive the pure controller with competing same-UID sessions, duplicate handoff, restart with reused generation number, late commit after cancellation, failed post-commit DNS verification and interrupted cleanup. Verify that only the admitted owner can commit, readiness stays false on failure and outstanding releases survive retries.

## 1. Qualify a single route first

On macOS 26.7.2 (25G332), arm64, Xray 26.11.9, the [single-route trial](https://github.com/nashabanov/moth/actions/runs/46783587126) verified ordinary-user denial, privileged acquisition, descriptor transfer, one routed IPv4/UDP echo and restoration after SIGTERM and SIGKILL of Xray. The trial retained the original helper descriptor through cleanup. That run used the C prototype. The [workspace helper trial](https://github.com/nashabanov/moth/actions/runs/46785080173) at `280cb7b` confirmed rejection of a different UID and an out-of-scope operation, then verified supervised cleanup after killing the helper at five acquisition milestones. The [successor recovery trial](https://github.com/nashabanov/moth/actions/runs/46787299282) then verified helper-owned address and route commit, five interrupted stages and preservation of a third-party host route on a held utun. A subsequent [baseline delivery trial](https://github.com/nashabanov/moth/actions/runs/46790017846) verified ordinary IPv4/UDP delivery before handoff and after drain in all eight cases. The [two-owner interruption trial](https://github.com/nashabanov/moth/actions/runs/46790700507) at `9595ad7` verified process and descriptor drain, kernel release of the single route, repeatable retirement of orphaned intent and ordinary UDP delivery with the supervisor running as a transient launchd job.

- [x] 1.1 Prepare a disposable dual-stack Mac, independent console, restorable baseline and controlled echo peer. Record OS/build, architecture, Xray identity, fixture commands, capture points and deadlines. Measure minimum authority for each acquisition and release.
  - The [hosted authority trial](https://github.com/nashabanov/moth/actions/runs/46793929966) measured ordinary and elevated operations on the same held utun. The runner delivered ordinary IPv4 on en0 and had no IPv6 default route. The [two-job CI drill](https://github.com/nashabanov/moth/actions/runs/46797538325) verified controlled IPv4 and IPv6 delivery to a separate Linux guest, loss of both paths, an external inspection and restore command during the outage, and restoration of the pre-rig network inventory. The Ubuntu controller reached the Mac over the GitHub management uplink throughout the isolated peer-link outage. The [rig procedure](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md) records the measured CI boundary and the console trial.
- [x] 1.2 Prototype a narrowly authorized helper opening one utun and passing the descriptor to ordinary-user Xray. Verify UID, selected host route and a unique peer echo, then repeat without the route. Reject an unauthorized client and an out-of-scope request.
- [x] 1.3 Interrupt after each acquisition and force engine/helper exit. Independently inventory processes, descriptors, interfaces, routes and DNS and verify baseline delivery. Record measured results or the unmet acceptance criteria before proceeding to full routing.

## 2. Build the CLI and service lifecycle

- [x] 2.1 Start with failing public contracts for tunnel setup/up PROFILE/down/uninstall and existing proxy commands. Cover missing helper, declined authorization, conflicting session, invalid pin and version mismatch. Preserve sanitized guidance and exit semantics.
  - The [CLI contracts](../../../../tests/tunnel_cli.rs) invoke the packaged CLI with a temporary catalog, a private daemon socket and an unpinned package fixture. Protocol contracts cover incompatible helper replies, and the disposable installation trial exercises the root service and missing-helper guidance after uninstall.
- [x] 2.2 Implement protected installation and launchd registration, enrolled-user authentication, restricted operations, compatible upgrade/rollback and removal. Test user-writable or substituted paths, interrupted installs and repeated setup/uninstall.
  - The [installation job](https://github.com/nashabanov/moth/actions/runs/47949421325) exercised repeated setup and uninstall, a compatible package upgrade, rejection of substituted package bytes, a different UID and an unsupported request. Installer unit tests cover failed activation, interrupted staging and recovery of the previous service definition.
- [x] 2.3 Drive activation, descriptor handoff, cancellation, deadlines, stale replies, daemon/helper restart and partial cleanup with deterministic event sequences before implementation. Integrate generation ownership, pinned user-mode Xray and tunnel-specific preflight within workspace boundaries.

  - The [lifecycle drill](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md#installed-service-and-user-daemon) observed pinned Xray attaching to the handed-off utun. Gated packet fixtures verified cancellation, process exits, restart and active uninstall. An unqualified route or resolver keeps readiness false.

## 3. Qualify full-tunnel behavior

- [x] 3.1 Implement dual-stack routes, tunnel DNS and isolated outer transport. Verify IPv4/IPv6 TCP and UDP, uncached system DNS, unsupported traffic and absence of direct fallback with labelled receipts, physical-interface capture and disconnected controls. Check application traffic to the peer address.
- [x] 3.2 Exercise CLI detach, down during startup, Xray termination, helper crash, Wi-Fi/gateway changes and concurrent route/DNS edits. Verify bounded recovery or disconnect, repeatable cleanup, preserved third-party settings and normal connectivity afterward.

The [acceptance run at abb9e17](https://github.com/nashabanov/moth/actions/runs/48201854148) passed on macOS 26.7.2 (25G332), arm64, with Xray 26.11.9. The [measurement record](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md#full-tunnel-acceptance-on-macos-2672-arm64) lists the receipts, capture controls, seven lifecycle cases and cleanup checks. The underlay changes used a controlled Ethernet pair and guest NIC. Physical Wi-Fi roaming remains unverified.

## 4. Deliver the qualified CLI

The 0.1.0 release requires the qualified system tunnel. Track each OS, architecture and engine combination separately.

- [x] 4.1 Package Homebrew first, with a compatible external Xray and explicit helper setup. Provide architecture-labelled GitHub Release archives, checksums and locked Cargo source installation of both executables. Document Xray prerequisites, administrator approval and qualified OS/engine combinations.
- [x] 4.2 Exercise fresh install, setup, ordinary-user connect/disconnect, upgrade, interrupted upgrade and uninstall for each channel on a recoverable Mac. Verify removal of the protected service before package removal and continued proxy-mode operation without helper setup.
- [x] 4.3 Run cargo fmt --check, cargo build --locked, cargo test --locked, the workspace boundary check and strict OpenSpec validation. Keep privileged trials separate from baseline tests and identify any unverified combinations in the release evidence.

On macOS 27.0.1 (26A434), arm64, the locked workspace build and tests, formatting, dependency-boundary check and strict OpenSpec validation passed. The archive test verified extraction, its SHA-256 and the packaged helper pin. A fresh Cargo install reported `moth 0.1.0`. These local checks exercised ordinary-user packaging. Full routing on macOS 27, Intel Macs and physical Wi-Fi roaming remain unverified.

The [package acceptance at 67673a8](https://github.com/nashabanov/moth/actions/runs/48436471383) passed for all three channels on macOS 26.7.2 (25G332), arm64, with Xray 26.11.9. One Homebrew setup required an explicit retry. The [rig record](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md#release-package-acceptance) describes the candidate tag, upgrade trigger, independent observations and teardown.
