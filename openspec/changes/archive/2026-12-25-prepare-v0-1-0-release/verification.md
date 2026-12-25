# Release qualification results

**Release rehearsal complete for 23ee497.** Both gates passed for the tested build. See the [decision record](release.md) before preparing new artifacts.

## Stable tag rehearsal

On 2026-12-25 (Moscow), the owner authorized a temporary public tag and draft for qualification only. Tag object `db699124bc91da12f0bd426baef899b7b158b0f4` peeled to the approved RC2 commit `23ee497bae91178500a72a7a256cd75a7bc35b59`. The [draft workflow](https://github.com/nashabanov/moth/actions/runs/51687835666) built the CLI and internal menu pairs. No release was published.

| File from the tag run | SHA-256 |
| --- | --- |
| moth-0.1.0-macos-arm64.tar.gz | `c739beda00aa0b541bfc869bb8cd7f7d5c1dd111d8d06569207074fb5da416cd` |
| moth-0.1.0-macos-arm64.tar.gz.sha256 | `12e0b75328d6072664f7c2b98096cd2d0169f8b02fd2bad941cd83cc29695cb9` |
| Moth-0.1.0-macos-arm64.zip | `e00551910c9b66a8669acb09d3b704d11a06b38d7999eeb205b2b5ac228f6eb2` |
| Moth-0.1.0-macos-arm64.zip.sha256 | `ce87d31537eb64c474cc0cfb798213decd1f192a7ef87a7905d9b49625bc43b4` |
| CLI executable | `9bcb90f18bfe23e34ce6e772df981e84f22e1af65b3be908eedfd07dfccf9df1` |
| CLI archive helper | `4a7fcd2ca54cec372107b2fef9b7507f0c08a62debddbf3e53d09ab6f9221160` |

On macOS 27.0.1 arm64, use `gh run download RUN_ID --name macos-arm64 --dir ci` and `gh release download v0.1.0 --dir draft` while the draft exists. Both draft files matched the tag run byte for byte and matched GitHub's digests. Both checksum files passed local verification. Run `sh tests/packaging/cli-release.sh draft 0.1.0` and `tests/packaging/menu-release.sh ci 0.1.0`. Both passed including tamper controls. The extracted CLI reported 0.1.0, both executables were arm64 and the helper matched the CLI pin. The native menu workflow passed with Homebrew and Terminal enabled. The ZIP and its checksum remained in CI.

Install from a fresh public clone of v0.1.0 with `scripts/install-macos-source.sh`. With verified Xray 26.11.9 first in PATH, the source and draft CLIs both passed `python3 -B tests/fixtures/release_recovery.py PATH_TO_CLI` for SOCKS5 and HTTP, each with 11 descriptors after every drain. Cargo uninstall left an empty bin directory.

The [isolated package run](https://github.com/nashabanov/moth/actions/runs/51688184462/job/159786394479) used macOS 26.7.3 (25G342) arm64, a Linux controller and Xray 26.11.9. Test-only commit `e94b0815535a1e58f45ba50dde63c7b9e9a62268` fetched the workflow artifact, cloned the public tag, compared all three public tap formulas to the checkout and used a fresh Homebrew cache. D1–D5 passed with the published source pins and normal dependencies. Six captures recorded 242, 183, 247, 207, 181 and 208 outer TCP packets with zero direct fixture DNS, HTTPS, echo or protocol 253 traffic. The rig verified menu-only launch, reinstall, coexistence, both proxy and tunnel delivery, interrupted helper upgrade recovery, removal and final inventory.

Draft 496727532 initially contained a generated changelog link. The reviewed text used the repository template, tag-pinned links, the actual archive digest, tested platforms and limitations. Editing the body without specifying the tag caused GitHub to return an untagged draft. Sending the explicit tag, target SHA and draft flag restored the association. Readback confirmed exact text, draft status and only the CLI pair. Always verify those fields again before publication. Anonymous download and browser quarantine remain untested.

The [tag CI](https://github.com/nashabanov/moth/actions/runs/51687835633) passed with 82.47% workspace line coverage and 127 Xray cases. Two macOS jobs expired in the queue before the successful attempt. The first package controller timed out before it obtained a Mac. The complete pair passed on retry.

After verification, the temporary draft, local and remote v0.1.0 tag and temporary package branch were deleted. A remote check confirmed no matching release, stable tag or test branch. Both RC tags remained intact. The digests above apply only to this rehearsal. Before a new tag, check for stale copies of the old ref, including in Homebrew caches. Verify the new resolved commit, package bytes and draft metadata independently.

## RC2 qualification

On 2026-12-24 UTC, the remote tag `0.1.0-rc.2` and clean clone resolved to `23ee497bae91178500a72a7a256cd75a7bc35b59`. Repeat the [remote installation procedure](distribution.md#remote-rc-installation-before-gate-a) with that tag. Use the same macOS 27.0.1 arm64 builder, toolchain and disposable formula substitutions as [RC1](#remote-candidate-installation).

- [Full CI](https://github.com/nashabanov/moth/actions/runs/51656267899) passed on Linux and macOS. Both regressions passed in the baseline and coverage runs. All 127 Xray cases passed. Workspace line coverage reached 82.47% on GitHub and 83.11% locally against 80%.
- [Single route](https://github.com/nashabanov/moth/actions/runs/51656272100/job/159681838389), [installation](https://github.com/nashabanov/moth/actions/runs/51656272100/job/159707746711) and [dual stack](https://github.com/nashabanov/moth/actions/runs/51656272100/job/159707747138) passed on macOS 26.7.3 (25G342). Earlier attempts timed out waiting for hosted Macs. The final rig verified interrupted operations, active removal, matching replacement and repeated removal. All 13 network captures excluded direct test DNS, HTTPS, echo and protocol 253 traffic. Route replacement restored ordinary delivery and baseline inventory. Both proxies recovered from link loss.
- The [package rig](https://github.com/nashabanov/moth/actions/runs/51656276141/job/159681850306) verified interrupted upgrade recovery and removal for staged Homebrew, archive and Cargo installs without an explicit retry. The six captures before and after reinstall showed zero direct test traffic. Final cleanup passed.
- The local CLI archive and Cargo install had identical helper bytes matching the corrected digest below. Both passed SOCKS5 and HTTP recovery. The private Homebrew run verified remote inputs, menu launch, upgrade, rollback, both removal orders and reinstall. Each proxy trial ended with descriptor counts of 11 after each of three drains. The Cargo bin directory was empty and the disposable prefix was removed. Both archive checks and the native menu workflow with Homebrew and Terminal enabled passed.
- Local SHA-256 values were `30ab32be6b30c3337d5b6a1e2aa5d8c4cee9607f0281396445726082eee581df` for the CLI tarball and `395d8dead83bd779d4cf1a5a677bb3aa33a1419b676a6c58c242b4bd3859e303` for the internal menu ZIP. Stable tap and draft checks remain pending.

## Gate A review

2026-12-25 · Codex reviewed `23ee497bae91178500a72a7a256cd75a7bc35b59` against the [acceptance matrix](acceptance.md). The tag, main and remote checkout agreed. Relative paths and heading targets resolved in the checkout and extracted CLI guides. Both local checksums passed again. The extracted CLI reported 0.1.0, exposed the four documented tunnel subcommands and carried the verified helper. The README, installation, profile and troubleshooting guides agree on Apple silicon, the pinned engine, local listener semantics, explicit recovery and removal. The changelog covers migration. The [release notes](../../../../docs/release-notes.md) remain a draft. At Gate B replace relative links with tag-pinned links, insert the measured platform list and actual digest, and review the generated draft against the notes.

| Cases | Observations on RC2 |
| --- | --- |
| A3–A4 | Both proxies recovered from link loss during startup and a pending request. Remote stop and stall, link loss, gateway change and carrier loss passed on the dual-stack rig. |
| A5–A7 | The recovery fixture and daemon crash tests covered worker, engine and listener release. The installation job drained packet ownership and restored interfaces after engine, daemon and helper exits. The single-route job confirmed recovery by a successor. |
| A9–A10 | Interrupted startup, disconnect and shutdown kept accepted operations accounted for. The installation job verified drain and restored interfaces. The CLI test distinguished progress polling from mutation replay. |
| A11–A12 | The two local proxy modes completed repeated switches with stable descriptor counts. The native menu test exercised competing clients. During a live tunnel the dashboard directed users to the CLI, proxy commands failed and the menu bridge disabled mutations. See the separate tunnel profile trial below. |
| A13 | The corrected helper passed active removal and repeated uninstall. All three staged CLI channels recovered from interrupted upgrades. Earlier interactive consent trials remain applicable because the RC2 change affects the service handoff after authorization. |
| A14 | Replacement paths and DNS entries survived cleanup. Three route replacements recorded 15, 28 and 17 sends before the last confirmed ready samples, no direct sends and positive capture controls. This evidence is limited to the sampled windows. |

### A11 tunnel profile handoff

The [supplemental run](https://github.com/nashabanov/moth/actions/runs/51685795220/job/159771928124) on macOS 26.7.3 arm64 used Xray 26.11.9 and a controlled Linux peer. Commit `68cce2071b13f77bccb86af818be370bb1b69907` has RC2 as its parent and changes only [ci_full_tunnel.py](https://github.com/nashabanov/moth/commit/68cce2071b13f77bccb86af818be370bb1b69907). The temporary test branch was removed. To reproduce, apply the [archived fixture patch](a11-tunnel.patch) with `git apply` and commit it on a disposable branch from `0.1.0-rc.2`, push that branch and run `gh workflow run macos-utun.yml --ref BRANCH -f dual_stack=true -f packages=false`.

Two distinct saved identities used the same controlled peer and pinned certificate. In the sequence lab → alternate → alternate → lab, each competing tunnel activation failed with a conflict and left the serving name, revision, generation and phase intact. Fresh labelled IPv4 and IPv6 TCP/UDP receipts and both DNS query types passed after each rejection. Explicit down released ownership before the next start. Each drain restored the network inventory and ordinary delivery, left no daemon children and returned to 11 daemon descriptors. The control socket disappeared on shutdown. All 17 physical captures in this supplemental run, including four added for A11, excluded direct fixture traffic. The installation, single-route and controller jobs also passed.

## Remote candidate installation

On 2026-12-24 the macOS 27.0.1 arm64 builder below fetched [0.1.0-rc.1](https://github.com/nashabanov/moth/tree/0.1.0-rc.1) from GitHub using the [remote installation procedure](distribution.md#remote-rc-installation-before-gate-a). The annotated tag and detached HEAD both resolved to a6996783ff1a8321b2fcabb0ed5e35bc93266261 after peeling. No stable tag was created.

- D5 used `scripts/install-macos-source.sh "$PWD/target/installed"` with an isolated Cargo target. The CLI reported 0.1.0 and the helper matched the RC digest below. With verified Xray first in PATH, `python3 -B tests/fixtures/release_recovery.py "$PWD/target/installed/bin/moth"` passed. Cargo uninstall removed both executables and left an empty bin directory.
- D1–D3 used the private Homebrew 7.0.20 harness in tests/packaging/menu-formula.sh with temporary formula contents. Set the Git tag to 0.1.0-rc.1 and version to 0.1.0 in both Moth formulas. Fetch and stage the menu formula's stable resource with Homebrew. Compare Cargo.toml, Cargo.lock, crates, src, scripts, Formula and macos recursively against the independent RC checkout. All matched. Install from the verified checkout using the local Rust toolchain, offline Cargo cache and checksum-verified upstream Xray ZIP. Menu launch, CLI linking, synthetic revision upgrade, rollback, both removal orders and reinstall passed. No package links or private prefix remained.
- The source CLI, linked CLI, standalone menu CLI and reinstalled CLI each passed three drained switches per proxy mode, peer loss and restoration, engine and daemon loss and teardown. Each descriptor series was 11, 11, 11. D4 used the [verified RC archive](#010-rc1--2026-12-24). The hosted rig below supplies the privileged evidence. No live system helper was installed during this remote source trial.

The unmodified stable tap, production dependency resolution and exact draft downloads remain unverified.

## Helper handoff and CLI progress

Local follow-up on 2026-12-24, macOS 27.0.1 arm64, after a699678. The published RC excludes these changes.

- Holding the ambiguous reply for 650 ms reproduced the old no-connection assertion. The CLI polls status after 400 ms. Run `cargo test --locked --test foreground ambiguous_reply_is_reported_without_replaying_down`. The updated fixture waits for a decoded status request before dropping the submitted command's reply. It checks the uncertain outcome and rejects any repeat mutation. The fourth stress run initially returned WouldBlock while reading a request. Explicitly restoring blocking reads on accepted sockets with a three-second timeout resolved it. CLI behavior is unchanged.
- Run `cargo test --locked -p moth-tunnel-helper macos::install`. A simulated departing service held its directory lock across unload. The replacement attempted the service's exclusive lock and failed with WouldBlock before the correction. Setup and rollback now wait up to five seconds per handoff for that lock and release it before starting a successor. Only lock contention is polled. The replacement loaded once, the new plist selected helper-b and the rollback record was gone. All seven installer tests passed, including repeated removal and rollback. This reproduces a race in the installer. The historical hosted failures lack the stage information needed to attribute them to it.
- Both focused regressions passed 20 consecutive repetitions each. Formatting, workspace boundaries, strict Clippy, locked build and all 222 baseline tests passed. With Xray 26.11.9 first in PATH, `cargo test --workspace --locked -- --ignored` passed all four installed-engine tests including 127 forwarding cases. Rebuild with `scripts/package-macos.sh target/rc-fix-dist` and run both archive and CLI release checks. The corrected archive passed, including tamper controls. Its extracted CLI passed both modes in release_recovery.py with descriptor counts of 11 after each of three drains per mode. Helper SHA-256 was `3069a1eec5d216ee18eaf194b0e2d5b1a992ccef50600f9c231baca48baf6d35`. Recheck privileged installation, replacement, recovery and release on a candidate containing this change.

## 0.1.0-rc.1 · 2026-12-24

The tag resolves to `a6996783ff1a8321b2fcabb0ed5e35bc93266261`. Run the [candidate build checks](distribution.md#pre-tag--candidate-builds) on a clean `git archive` export. The local builder ran macOS 27.0.1 (26A434) arm64, Cargo 1.99.0, Swift 6.4.2 and Homebrew 7.0.20. Cargo reports version 0.1.0. These digests identify local builds only. Recompute the draft digests separately.

| Local artifact | SHA-256 |
| --- | --- |
| moth-0.1.0-macos-arm64.tar.gz | `ce17bf333a84529ae26719fadd38d26b3c75715f7c0eb07fc21a680e65e5452a` |
| Moth-0.1.0-macos-arm64.zip | `b906ae6779a1b1b26dda66549a22f6c6d65a46faae0506ac0ff3982714c1e656` |
| CLI helper | `bdb1e4fb98a4a56d571d6b7888db2e01ebc8f6976e40ce4b34640c5902555dc7` |

Both archive checks passed, including rejection of modified files. `sh tests/packaging/cli-release.sh dist 0.1.0` also rejected an unrelated checksum and verified the helper pin, offline guides and invalid helper pairs. The ZIP passed strict signature checks and the native menu workflow with Homebrew and Terminal enabled. Both extracted CLIs rejected missing Xray and an incompatible executable ahead of the pinned engine in PATH. Each reported the expected failure and guidance, released ownership and stopped its private daemon.

Set `MOTH_TEST_XRAY_ZIP` to the verified upstream 26.11.9 arm64 archive and run `tests/packaging/menu-formula.sh`. The disposable Homebrew prefix passed menu-only launch, synthetic upgrade, rollback, both removal orders and reinstall. Run `scripts/install-macos-source.sh` twice with independent fresh roots. Both refused reuse without changing either binary. The helper matched the archive and both uninstalls left empty bin directories.

With the pinned engine first in PATH, `python3 -B tests/fixtures/release_recovery.py PATH_TO_CLI` passed for the extracted CLI and second source installation. The formula harness also passed for the linked CLI, the remaining app after CLI removal and the reinstalled CLI. Each run used private loopback peers. For both SOCKS5 and HTTP the daemon descriptor counts were 11, 11, 11 after three drained switch cycles. Late replies, peer stall and loss, engine and daemon loss, explicit recovery and teardown passed.

The first local baseline run failed at `tests/foreground.rs:570`. The test expected no subsequent socket connection after losing the reply to `down`. It did not decode that connection. Repeating the suite on the same export passed this test. To investigate, read the length-prefixed command on a private fixture socket, close without replying immediately or after 650 ms, then decode every queued command after the client exits. Three repetitions per delay on each of the debug and archived clients observed exactly one `down`. Only the delayed cases included a second command, always `status`. All 12 clients reported uncertainty. The assertion remains sensitive to progress polling.

The full local repeat passed formatting, dependency boundaries, Clippy, locked builds, baseline tests and installed-engine tests. With cargo-llvm-cov 0.9.4 and Xray 26.11.9, the matrix reported 127 successful HTTP forwarding and listener release cases. Combined workspace line coverage reached 83.06% (9,536 of 11,481 lines). The threshold was 80%.

The [single-route job](https://github.com/nashabanov/moth/actions/runs/51650803740/job/159656061725) and the [dual-stack Mac](https://github.com/nashabanov/moth/actions/runs/51650803740/job/159656061636) with its [Linux controller](https://github.com/nashabanov/moth/actions/runs/51650803740/job/159656061622) passed on the RC tag. On macOS 26.7.3 (25G342) the 13 sampled physical captures contained no direct test DNS, HTTPS, echo or protocol 253 packets. Three route replacements recorded 18, 12 and 17 sends before the last confirmed ready samples, zero direct sends and positive capture controls. Remote stop and stall, engine, helper and daemon loss, stalled forwarding, link, gateway and carrier changes passed. Both proxy modes recovered from an outage during startup and a pending request. The final inventory check passed.

The [package run](https://github.com/nashabanov/moth/actions/runs/51650808167/job/159656078082) passed on macOS 26.7.3 (25G342) with a Linux peer. The rig used a local tap with rewritten source URLs, a freshly built archive and locked Cargo installs. Menu-only launch and reinstall passed. Homebrew, archive and Cargo each passed proxy and tunnel checks before and after reinstall, interrupted upgrade recovery and removal. The six captures recorded 216, 213, 225, 252, 183 and 185 outer TCP packets with zero direct test DNS, HTTPS, echo or protocol 253 packets. Final inventory matched the baseline.

No hosted package operation needed a retry. The [earlier Homebrew retry](https://github.com/nashabanov/moth/actions/runs/48436471383/job/148776507136) remains the live evidence. On the local Mac, run the unchanged `manage` function from ci_packages.sh with Bash strict mode, a temporary plist pointing to a canonical fixture path, two distinct helper files and a stub CLI recording each call. For both setup and uninstall, return exit 1 with the unknown-outcome diagnostic. Each known image allowed one retry. A second failure stopped there. Unexpected image bytes, path, diagnostic or exit code stopped after the first call. All 14 cases passed. Temporary directories were removed. This checks the rig's retry policy. The original intermittent service failure remains unexplained.

The [full CI run](https://github.com/nashabanov/moth/actions/runs/51650798716) passed for the same SHA. GitHub cancelled the first macOS job while waiting for capacity. The [macOS retry](https://github.com/nashabanov/moth/actions/runs/51650798716/job/159663942160) passed both runs of the ambiguous reply test, all 127 installed-engine checks and the 80% workspace line gate at 82.42% (9,123 of 11,069 lines).

The [installation retry](https://github.com/nashabanov/moth/actions/runs/51650803740/job/159663721069) passed on macOS 26.7.3 (25G342) after the first job expired waiting for a runner. The rig verified protected permissions and bytes, lifecycle interruptions, active tunnel removal, rejection of a substituted helper and replacement with the matching rebuilt CLI. Repeated uninstall left no protected directory, plist or launchd job. The absent-service check failed as expected without starting a daemon.

## Detached tunnel startup · 2026-12-24

On fd791b2, macOS 27.0.1 (26A434) arm64, Homebrew Xray 26.11.9, the operator disconnected the other VPN and ran the local trial with an isolated catalog. The SOCKS5 HTTPS check completed in 348 ms wall time, the exit changed and the resolver returned a root NS reply over TCP. After setup, `moth tunnel up trial` reported engine exit after 106 ms. No tunnel route was sampled. The test stopped the daemon, released the listener, removed the helper and temporary data, and verified the original routes, DNS, IPv4 exit and HTTPS.

The CLI starts its daemon with umask 0177. The hosted rig starts `__daemon` directly. Under 0177 the requested 0700 probe directory became 0600. Reproduce with `cargo test --locked -p moth-xray tunnel_dns_socket_is_private_and_reachable_under_daemon_umask`. Before the fix, Unix socket bind returned EACCES. With a synthetic Trojan gRPC REALITY profile and a datagram socket pair on FD 0, the installed engine exited 255 on socket creation with 0600 and stayed running with 0700. The engine was reaped and the temporary directory removed.

The patched worker restores 0700 on the newly created probe directory. Bind, connect and directory removal passed under 0177. The full locked suite and isolated UDP datapath passed. The patched CLI built by `scripts/build-macos-tunnel.sh release` has SHA-256 `9dbf9e722c86f02585af6c2527d8398af9eb684faca06ce23a3e2693c8ceb791`.

**Live retry passed** on the same Mac at 02:43:58 local time with the patched CLI and helper SHA-256 `bdb1e4fb98a4a56d571d6b7888db2e01ebc8f6976e40ce4b34640c5902555dc7`. The local harness (`python3 target/live/vpn.py`, outside version control) used a temporary Trojan gRPC REALITY profile. With the other VPN disconnected, direct IPv4 HTTPS worked and there was no native IPv6 route or successful IPv6 HTTPS control. SOCKS5 ping took 368 ms wall time and the resolver returned a root NS reply over TCP.

After `moth tunnel setup`, normal CLI startup via `moth tunnel up trial` succeeded in 1,403 ms of monotonic command time. Both address families used the same utun and the default resolver matched the configured DNS server. System A and AAAA lookup and unproxied HTTPS checks over IPv4 and IPv6 passed. The external IPv4 address matched the SOCKS5 exit and differed from the direct baseline. After `moth tunnel down`, `moth daemon down` and `moth tunnel uninstall`, the listener was free, the helper and trial data were absent, and the sampled routes, default DNS, direct HTTPS and original IPv4 exit were restored. This verifies the local fix on one network. Repeat affected distribution cycles on the final candidate.

## Hosted candidate ba7c055 · 2026-12-24

Dispatch `macos-utun.yml` at ba7c055745bc3df9dbded679e13f14a0f12b5993 with `dual_stack=true` and `packages=false`. [All four jobs](https://github.com/nashabanov/moth/actions/runs/51457366643) passed. The [Mac](https://github.com/nashabanov/moth/actions/runs/51457366643/job/159013706470) ran macOS 26.7.3 (25G342) arm64 with pinned Xray 26.11.9 and a Linux peer. The controller verified the outage and authorized restoration. Both proxy protocols recovered from link loss at startup and during a pending request.

Remote stop and stall, engine, helper and daemon loss, forwarding stall, gateway, carrier and link changes passed. The 13 sampled captures reported zero direct test DNS, HTTPS, echo or protocol 253 packets. Three route replacements recorded 29, 16 and 21 sends before the last confirmed ready samples, zero direct sends and positive capture controls. Ordinary delivery and baseline inventory returned. The final rig cleanup passed. Physical sleep, Wi-Fi roaming and reboot remain separate.

With `packages=true` and `dual_stack=false`, the [package run](https://github.com/nashabanov/moth/actions/runs/51457371709/job/159013721708) passed on macOS 26.7.3 (25G342) with a Linux peer. Staged Homebrew, archive and Cargo installs each passed forwarding before and after reinstall. Six physical captures recorded 252, 192, 189, 223, 218 and 180 outer TCP packets respectively, with zero direct test DNS, HTTPS, echo or protocol 253 packets. Each cycle verified network restoration. After saving the rollback record and unloading the service, setup restored the expected helper and cleared the record for each channel. Repeated uninstall and final removal passed. No uncertain-outcome retry was observed.

Both attempts at [main CI](https://github.com/nashabanov/moth/actions/runs/51207012815) stopped before acquiring a hosted runner. GitHub reported macOS arm64 capacity constraints. The exact-SHA workspace and coverage checks remain unverified for this commit.

## D2 Terminal permission · 2026-12-24

On fd791b2, macOS 27.0.1 (26A434) arm64, build with `scripts/build-macos-menu.sh --app-only` and check with `codesign --verify --deep --strict target/Moth.app`. The local MothMenu SHA-256 was `a60559df8a46d00acec2ee7a2809e17f8d31eb829ad764941c819c91a59a865b`. Use the loopback HTTPS peer from `tests/fixtures/verification_workflow.py`, an isolated catalog and runtime and a synthetic trial profile. Start the proxy with the bundled CLI. Launch the app through Launch Services with the same catalog and runtime. The Terminal shell inherits its own environment.

With the menu closed before each trial, run `tccutil reset AppleEvents com.github.nashabanov.moth.menu`, launch Moth and select Open in Terminal. The operator reported that denial left Terminal closed and displayed the Automation permissions guidance. After the second reset, the operator allowed control and observed the TUI open twice with a prompt only on the first attempt. The peer received four HEAD requests across baseline, denial and menu exit, relaunch and the two successful Terminal launches. The proxy generation stayed unchanged at each check.

The test daemon stopped and the listener closed. One test TUI was still attached to a tty after the trial. It was no longer present after cleanup with a path-guarded SIGTERM. No Moth or Xray process or default control socket remained. The temporary bundle, harness and peer data were removed. The operator's approval was left in place. This verifies the permission flow on the existing account.

## D2 current account · 2026-12-24

Repeat on fd791b2, macOS 27.0.1 (26A434) arm64, Xray 26.11.9. Build with `scripts/build-macos-menu.sh --app-only` and verify with `codesign --verify --deep --strict target/Moth.app`. With no running Moth or Xray and no default runtime, temporarily rename the account catalog. Use the Launch Services driver in `tests/menu/Package.swift` adapted to the standard catalog and runtime paths and wait three seconds after catalog creation. The local 0.1.0 accessory created a clean catalog without a daemon. An AppKit check using the same paths observed Disconnected, No saved profiles, disabled Disconnect, enabled Open in Terminal and a successful Quit Moth. Restore the original directory before running synthetic traffic. File hashes, inodes and modes matched.

Run `tests/menu/workflow.py` with the bundled CLI, native test driver and both `MOTH_TEST_HOMEBREW=1` and `MOTH_TEST_TERMINAL=1` in isolated directories. Switching, latency display, two home receipts across menu exit, Terminal dashboard launch and exit, pending switch cancellation, activation, office receipt and disconnect passed. The listener closed, no Moth or Xray process or default runtime remained, and the test bundle and drivers were removed. The existing macOS login retained its permissions. See the [subsequent permission trial](#d2-terminal-permission--2026-12-24) for denial and consent.

On ba7c055, macOS 27.0.1 (26A434) arm64, stage the menu and pinned Xray 26.11.9 through the private Homebrew formula harness. The signed bundle passed strict verification. SHA-256 values were `b6f1830d9553c3e67831f05249b5414d633c5dfb4b42834fdd483f5995e522b6` for MothMenu and `53952d17f9b6a26592d8f1b1cac0ed468e0faf5a86d8ae2a34c03b57e18d1d3c` for its CLI.

For this local variation of [menu verification](../../../../docs/menu-testing.md), stop all Moth processes, confirm the default runtime is absent and temporarily move the existing catalog aside. Launch the staged bundle through Launch Services with the default account paths and a system-only PATH. The accessory created a clean catalog without starting a daemon. The AppKit driver and bundled CLI then used the account paths, a test CA, two loopback peers and the staged engine. Profile selection, switching, latency display, continued service after menu quit, disconnect during a pending switch and a fresh activation passed. The Terminal driver opened and closed the dashboard and restored terminal mode. No new consent decision was established.

The daemon exited, the listener was released and the test runtime, catalog, bundle and staging directory were removed. The original catalog and history were restored with matching file hashes, identities and permissions. This account retained its macOS permissions. The [permission trial](#d2-terminal-permission--2026-12-24) covered first-use denial and consent separately.

## A13 helper authorization · 2026-12-23

On 1051e30, macOS 27.0.1 (26A434) arm64, build with `scripts/package-macos.sh target/a13/dist` and verify with `sh tests/packaging/cli-release.sh target/a13/dist 0.1.0`. The D4 CLI SHA-256 was `09b0241bfc24963388691f9395bbcf81b3d8e95684799459743b6059f45a8369` and the helper SHA-256 was `bdb1e4fb98a4a56d571d6b7888db2e01ebc8f6976e40ce4b34640c5902555dc7`. Missing and mismatched pairs failed before authorization.

As the connecting user, run `moth tunnel setup` twice on an initially absent service. Both operations succeeded in slot A. Check the root-owned plist, enrolled UID, executable permissions and bytes, launchd job and `moth-tunnel-helper inspect-installation-v1`. Repeating setup with the ad hoc re-signed test helper and rebuilt matching CLI described in ci_install.sh switched to slot B. Two calls to `moth tunnel uninstall` succeeded. The job, protected directory and plist were absent after each removal.

A separate run after `sudo -k` declined setup with Ctrl-D at the sudo password prompt. The CLI exited 1 with the expected denial diagnostic. An earlier EOF at the harness prompt never reached sudo and was excluded. Independent checks found launchctl exit 113, helper inspection exit 66 and no protected paths. Both after uninstall and after denial, two synthetic profiles delivered fresh loopback HEAD requests via Xray 26.11.9. The daemon stopped, its socket and temporary configs disappeared and the listener port was reusable.

D5 preflight with `scripts/install-macos-source.sh target/a13-source/install` produced byte-identical binaries and passed the same missing-service, package mismatch and proxy controls. For D5, run the installed CLI from the private Cargo root. After `sudo -k`, declining the password prompt returned exit 1 and left the installation absent. Authorized setup and repeated setup both verified slot A. The synthetic replacement switched to slot B. Two uninstalls succeeded. Independent inspection confirmed launchctl exit 113, helper inspection exit 66 and no plist or protected directory. Two local HEAD requests and teardown passed after denial and again after removal. After verifying the package hashes, `cargo uninstall --root target/a13-source/install moth moth-tunnel-helper` removed both test executables.

For staged D1 on the same Mac, the linked Homebrew CLI exited 1 before a password prompt. Independent inspection found no service or protected paths. The original harness classified any failure other than denial as uncertain. A disposable invalid helper reproduced the difference for setup and uninstall. Executing the linked CLI reported a missing helper while the keg executable reached digest validation. The CLI now resolves its own link before opening its sibling without following helper links. The regression in `tests/packaging/macos-archive.sh` failed before the fix and passed afterward. A rebuilt private keg passed the preflight and both local proxy checks.

D1 passed on the patched working tree based on 1051e30. The private Homebrew revision 0.1.0_1 used CLI SHA-256 `4b60228377e804c136bbe9d4cdb92aed58b2056938b38d2af667f2bd6639d0bd` and the D4 helper digest. Invoke the linked CLI from the private prefix. After `sudo -k`, Ctrl-D at the first setup password prompt returned exit 1 with denial guidance. No service remained. Explicit setup and repeat setup verified slot A. The synthetic upgrade verified B and the linked CLI restored A. Two linked uninstall requests succeeded. Independent inspection found launchctl exit 113, helper inspection exit 66 and no plist or protected directory. Two local HEAD checks, daemon shutdown and listener rebind passed after denial and again after removal. The private CLI kegs, pinned Xray keg and links were removed.

No system tunnel was started. Controlled forwarding, recovery after an uncertain installation and affected package checks on the final candidate remain unverified.

## Local package checks · 2026-12-23

Tested a clean export of `4543b1aabe103633e0958fca83e7dbd3a8f125f5` on macOS 27.0.1 (26A434) arm64, Homebrew 7.0.20, Cargo 1.99.0, Swift 6.4.2 and pinned Xray 26.11.9. The archive and source CLI shared SHA-256 `8346f18601089c1e136c52bb565752ff6037af1301a3a1e3c8e2ee27637b4f89`. Repeat the [package commands](distribution.md) after the concurrent guide and packaging edits land.

For D4 and D5, keep a private catalog across the earlier CLI, candidate archive, fresh extraction and two source installs. For D1–D3, use a second catalog across the CLI formula, synthetic upgrade, rollback, bundled CLI after standalone removal and CLI reinstall with the engine reinstalled. The local harness used Homebrew formula and Keg APIs in a private prefix. At each of the ten checkpoints both profiles retained identical saved bytes, IDs and revisions. Each delivered a new loopback HTTPS HEAD. Stop the active daemon before changing binaries and verify socket and snapshot absence and port rebind. Both source installs rejected an occupied root without changing either binary. Cargo left metadata and a bin directory in the disposable root.

The packaged menu launched passively. An AppKit driver selected office then home, quit and confirmed another home HEAD through the surviving session. Reopening and disconnecting released the listener. Both removal orders passed. The archive tests rejected altered copies. The trial excluded interactive helper authorization, a fresh GUI login, Terminal consent and live public installs. Keep the earlier uncertain setup and uninstall observations open.

## A8 · local SOCKS5 and HTTP reboot rehearsals · 2026-12-21

Partial on da71bab, macOS 27.0.1 (26A434) arm64, pinned Xray 26.11.9. In the SOCKS5 trial the physical Mac restarted after seven loopback HEAD receipts with an active synthetic profile. This fixture used persistent private directories for TMPDIR, MOTH_RUNTIME_DIR and MOTH_CATALOG_DIR. After login the boot identity had changed. The listener port was reusable. One mode-0600 configuration snapshot and the control socket remained. The first inventory assertion stopped on the snapshot. The follow-up measured each resource independently.

With the original runtime, connection was refused, the lock was free and its record matched the socket. `moth status --json` exited 1 with no JSON and reported daemon unavailability. `moth daemon up` exited 1 with unknown state and preserved the socket. After restoring the loopback peer and HTTPS origin, `moth up office` replaced the recorded socket. `moth ping office` verified one new HEAD in 9 ms. Two snapshots existed while connected. `moth down` and `moth daemon down` cleared outstanding work, released the ports and socket and removed only the new snapshot. The pre-boot snapshot retained its original inode.

The HTTP trial restarted the same Mac after five HEAD receipts. At 73 seconds from arming, the boot identity had changed, the port was reusable and one snapshot and socket remained. The socket refused connection and the lock was free. Comparing the four fields in `crates/moth-transport/src/endpoint.rs` against the socket metadata showed a device number mismatch only. The inode and both ctime fields matched. The device number in the earlier SOCKS5 lock also differed from its filesystem after this second reboot. The observations do not establish a protocol-specific failure.

In the original HTTP runtime, `moth status --json`, `moth daemon up` and `moth up office` each exited 1 with unreachable socket and unknown state guidance. The socket was preserved. With the original catalog, port, TMPDIR and restored local peer, changing only MOTH_RUNTIME_DIR to a fresh private directory allowed explicit startup and a verified HEAD in 17 ms. Shutdown cleared outstanding work, released both proxy ports and the new socket and left the pre-boot socket and snapshot intact. Recovery in the original runtime remains blocked. Preserve the ownership checks when investigating recovery.

Keep A8 open. Investigate snapshot retention separately from socket recovery. Persistence in the default macOS temporary directory, pre-login state, off-host delivery and tunnel recovery remain unverified.

### Local regression checks after the A8 changes

Working tree based on da71bab, same Mac and engine. Release CLI SHA-256 `09b0241bfc24963388691f9395bbcf81b3d8e95684799459743b6059f45a8369`. Run `scripts/build-macos-tunnel.sh` then `python3 tests/fixtures/release_recovery.py "$PWD/target/release/moth"` with the pinned engine first on PATH. SOCKS5 and HTTP each completed three switch cycles (11 daemon descriptors after each drain). The origin received new HEAD requests, no named configuration remained at readiness, and explicit up recovered the original runtime after daemon loss without fixture unlink. The socket and listener were released after shutdown.

A separate local daemon kill with restored loopback peers verified original-runtime recovery. Fresh HEAD checks took 13 ms (HTTP) and 15 ms (SOCKS5). Both had zero snapshots while ready and after drain. These timings measure the verification request only. The lock tests reject a copied record on a different lock inode and a legacy record with a different device number. Repeat both physical reboots on the final candidate and inspect the old runtime before any new activation. The startup window before config release and physical tunnel behavior remain unverified.

### Physical HTTP and SOCKS5 retries on the patched working tree

On the same Mac and release binary above, run `python3 target/a8/run.py reboot http`, restart manually and run `python3 target/a8/run.py resume http` after login. Local trial `reboot-http-vpg0c1hd` recorded six HEAD receipts before restart. The boot identity changed. At 119 seconds from arming the original port was reusable, no snapshot remained and the refused socket matched the unlocked record. Explicit `moth up office` replaced the socket in the original runtime. A new local HEAD verified in 14 ms. Shutdown released the ports and socket with zero snapshots. A separate fresh runtime also drained cleanly. The harness did not record the pre-boot device number, so a change of mount number cannot be confirmed for this trial.

Run `python3 target/a8/run.py reboot socks`, restart manually and run `python3 target/a8/run.py resume socks` after login. Trial `reboot-socks-dxky0sld` used the same binary and recorded five local HEAD receipts before restart. The boot identity and the device number of the lock file both changed. At 80 seconds from arming, the original listener port was free and no configuration snapshot remained. The socket refused connections, the lock was free and the record matched. Explicit daemon startup preserved the socket. Explicit `moth up office` replaced it in the original runtime. The origin received one fresh HEAD and verification took 16 ms. Both ports were released, the socket was gone and zero snapshots remained after shutdown. The separate fresh runtime also drained cleanly.

Both local proxy retries passed, including recovery across a confirmed device number change for SOCKS5. Keep A8 open for pre-login observations, independent delivery and system tunnel recovery on the final candidate.

## Candidate follow-up · 2026-12-18

The previous squash `697cc66` passed [ordinary CI](https://github.com/nashabanov/moth/actions/runs/49944735026) and [helper acceptance](https://github.com/nashabanov/moth/actions/runs/49944734985). The following runs change only test fixtures and documentation. Recheck CI for the final SHA.

On macOS 27.0.1 (26A434) arm64 with Homebrew 7.0.20, the internal ZIP with SHA-256 `d521b5b42f73912650bda7b4ee6a816316d1ee39b5848475fbad8fb8998adb69` passed `MOTH_TEST_HOMEBREW=1 MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh path/to/Moth-0.1.0-macos-arm64.zip`. The native harness launched a real Terminal dashboard, observed terminal mode change and restoration on termination, checked the original session generation and received a second ping. Restricted-PATH activation, daemon shutdown, socket removal and listener release passed. This exercises the granted path in the harness. The later [manual trial](#d2-terminal-permission--2026-12-24) covered both permission choices from the menu.

The private prefix run at `47247ba` passed `MOTH_TEST_XRAY_ZIP="$PWD/target/qualification-0.1.0/pinned/xray.zip" tests/packaging/menu-formula.sh`. It launched the menu before linking any CLI into that prefix, replaced and rolled back the menu, exercised both removal orders and reinstalled the pinned engine and CLI. Each of three recovery runs per protocol completed three switches with daemon FD counts of 11, 11, 11, peer interruption, engine and daemon loss, recovery and final teardown. This uses local checkouts and synthetic revisions.

D3 used the extracted CLI with one saved synthetic office profile, the HTTPS peer and cleanup probes from tests/fixtures/release_recovery.py. Restart the private daemon between PATH choices and run `moth up office`, `moth status --json` and `moth daemon down` each time. With an empty search directory the CLI exited 1 with `missing_binary`. With a stub reporting Xray 1.0.0 before the genuine pin it exited 1 with `unsupported_version`. Both reported failed, no outstanding work and no private path in the CLI error. Putting the pin first (executable SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`) gave connected, one `moth ping office` receipt and successful down. Every shutdown released the socket, snapshots and listener.

[Full trial at 47247ba](https://github.com/nashabanov/moth/actions/runs/50186626789/job/154772948707), macOS 26.7.3 (25G342) arm64, pinned Xray 26.11.9. Dispatch macos-utun.yml with dual_stack=true. The guest stopped the remote Xray and confirmed connection refusal, then in a separate session suspended it and observed the stopped process. The HTTPS origin returned 204 during each outage. Captures through fault injection saw 356 and 188 outer TCP packets respectively and zero direct DNS, HTTPS, echo or protocol 253 packets. Both sessions drained within the 45-second observation budget. Direct receipts and baseline inventory returned before restoring the guest engine. Explicit tunnel up restored labelled TCP and UDP on both families. Link, gateway and carrier loss, three host route replacements and daemon, helper and engine loss passed again.

On that same isolated link, SOCKS5 and HTTP each admitted a local session with the guest NIC down. Both families failed independent probes. A proxied request failed without an origin receipt. Link restoration delivered a fresh HTTPS 204. After the origin logged a second request the fixture disabled the link before its delayed response. Curl timed out, independent probes failed again and a fresh 204 arrived after restoration. Both trials ended with daemon shutdown, restored inventory and ordinary receipts. These synthetic transitions do not reproduce physical roaming.

[Installation at 5d39992](https://github.com/nashabanov/moth/actions/runs/50187744332/job/154776803429) passed all eight lifecycle cases. With the packet FD acquired, interrupting the up waiter returned 130 and ownership continued. At observed engine TERM, interrupting the first down waiter also returned 130. A second down succeeded, the child exited and the interface list returned to baseline. Ordinary tunnel down retained control. Repeating with daemon down removed the control socket and the daemon exited zero. Separate cancellation, engine, helper and daemon exits, pinned failure and active uninstall passed.

[Dual-stack repeat at 5d39992](https://github.com/nashabanov/moth/actions/runs/50187744332/job/154776804065) and [ordinary CI](https://github.com/nashabanov/moth/actions/runs/50187739762) passed. With the guest NIC disabled and both families independently unreachable, tunnel up exited 1 within the 35-second command limit, with no connected state at completion or outstanding ownership. Restoring the link recovered direct delivery and allowed an explicit up. During peer refusal and suspension the Mac sent a fresh datagram while the tunnel was still owned. Neither label reached the guest before restoration or by the end of fresh exchanges after explicit restart. The capture windows contained 432 and 243 outer TCP packets respectively and no direct test traffic. Both proxy link trials and all three route replacements passed again. Task 1.4 covers the tested barriers. Physical power and network changes and cross-client review on the final build remain separate checks.

[First expanded package trial at e22bbd1](https://github.com/nashabanov/moth/actions/runs/50186847431/job/154773707797) passed menu-only install, launch and reinstall, CLI and engine reinstall, proxy and tunnel use, and menu launch after CLI removal. Removing the last client automatically removed moth-xray. A second unconditional uninstall failed, so this run provides no archive or source result. The fixture now checks whether the engine remains before requesting removal and checks for a leftover opt link or Cellar directory. The installation guide reflects the same dependency behavior.

After the installation guide change at e2ed049, `scripts/package-macos.sh` produced local CLI archive SHA-256 `911aee385808107d7e3b0dee453afbd366e400ef65bc5c92d08af03c969629c9`. The extracted guide matched the checkout. Both executables matched the previous local squash byte for byte. Both archive checks passed and rejected altered copies. The internal menu ZIP was unchanged.

[Package repeat at e2ed049](https://github.com/nashabanov/moth/actions/runs/50188506110/job/154779432992) passed on macOS 26.7.3 (25G342) arm64. Dispatch macos-utun.yml with packages=true. The private tap used file URLs and the candidate commit for both client formulas. The engine came from its pinned upstream archive. The menu passed brew test and passive launch alone, after reinstall and after removing the CLI. Homebrew removed the engine with the last client. The opt links and engine Cellar directory were absent. The source installer rejected its occupied root.

| CLI channel | Outer TCP packets on first install | After reinstall |
| --- | ---: | ---: |
| Homebrew | 264 | 182 |
| Local CLI archive | 227 | 177 |
| Source | 238 | 187 |

All six cycles passed proxy startup before setup, tunnel forwarding, teardown and inventory comparison. Captures contained zero direct test DNS, HTTPS, echo or protocol 253 packets. Each channel recovered from interruption after launchd unload, verified the matching image, repeated uninstall and removed its CLI. No explicit management retry was needed. The earlier uncertainty remains unexplained. Each cycle used a fresh catalog. Retained data across Homebrew and source replacement, interactive consent and final GUI checks remain open. No public tap or draft download was tested.

A separate local D4 trial used a single private catalog and loopback HTTPS peer across three fresh extractions, first the local squash archive, then the updated archive twice. Only the first cycle ran edit. Every cycle passed up, one fresh ping receipt and daemon down while serving. Each released the socket, listener and snapshot. Removing each extracted bundle left profiles-v1.toml byte-identical. The builds share the same executable bytes, so this checks reinstall continuity only.

[Ordinary CI at e2ed049](https://github.com/nashabanov/moth/actions/runs/50188499615/job/154779403494) passed the installed-engine suite and measured 82.30% workspace line coverage against the existing 80% gate. The subsequent local evidence edits and squash have a different commit identity.

Local `cargo fmt --check`, `cargo build --locked`, `cargo test --locked`, `python3 scripts/check-workspace.py` and strict OpenSpec validation passed. No sleep, radio changes, reboot or privileged networking ran on the workstation. A1/A2/A8 need a Mac with independent console access, controlled Wi-Fi and a recoverable dual-stack network.

## Local stabilization results · 2026-12-17

**Historical baseline.** Uncommitted working tree based on `185cb07f459374c47c40014a9e13261441846f5c`. Repeat on the frozen commit and retain CI links. These hashes identify local samples only.

macOS 27.0.1 (26A434), arm64, Rust and Cargo 1.99.0, Python 3.13.18. Homebrew xray 26.11.9 Custom (go1.27.3), SHA-256 `d078e3636899f76db97064d07fdc0f3f27450ed72bc3ccd44974e7d61989d4d4`. The pinned moth-xray keg remains unqualified. Cargo.lock SHA-256 `a6cae245747f52014719cbebdb820476dc9bd19e52c22cc85707edac423823f0`. Source installation warned about yanked pin-project-lite 0.2.18. Updating that lock entry to 0.2.19 cleared the warning.

## Regressions

| Failure reproduced before correction | Passing observation after correction |
| --- | --- |
| A6 proxy listener or snapshot survived daemon SIGKILL beyond six seconds | `cargo test --locked --test foreground daemon_crash` exercised validation, ready, switch candidate, isolated verification and interrupted drain with synthetic engines. Engine locks released, ports reusable, snapshots gone and unrelated entries preserved. |
| A14 cleanup deleted a substitute at the snapshot path | `cleanup_preserves_a_replaced_snapshot_until_explicit_retry` preserved it and kept cleanup outstanding until operator intervention and retry. |
| 07 dashboard offered ordinary disconnect during a tunnel | `tunnel_dashboard_directs_disconnect_to_cli` verified CLI guidance. Real concurrent clients remain open. |
| 08 retired tunnel exposed older same-name proxy history | `tunnel_failure_remains_visible_after_retirement` verified the retained tunnel attempt with a synthetic controller. Repeat with the installed helper. |
| CLI checker accepted a digest for an unrelated file and package lacked guides | Archive checks now require the expected digest target, paired helper and offline guides. Altered copies fail. |

## Local runs

All commands below passed. Loopback tests required an environment allowing local sockets. No privileged changes were made.

```sh
cargo fmt --check
cargo fmt --all --check
cargo build --locked
cargo test --locked
cargo test --locked -- --ignored --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/check-workspace.py
python3 -B -m unittest discover -s crates/moth-tunnel-helper/tests/macos
```

The ignored suite used installed Xray for the peer matrix and named terminal workflow. The seven Python tests are unprivileged contracts.

```sh
out=target/qualification-0.1.0/licensed
scripts/package-macos.sh "$out"
sh tests/packaging/cli-release.sh "$out" 0.1.0
scripts/build-macos-menu.sh --dist "$out"
tests/packaging/menu-release.sh "$out" 0.1.0
MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh "$out/Moth-0.1.0-macos-arm64.zip"
tests/packaging/menu-formula.sh
(cd "$out" && shasum -a 256 -c *.sha256)
```

| Local file | SHA-256 |
| --- | --- |
| moth-0.1.0-macos-arm64.tar.gz | `1253b0056c3ab0363c1e97364f0d6b00038ad92b626d51f9533ed2eea76ff2fe` |
| Moth-0.1.0-macos-arm64.zip (internal) | `a17dd541ef9239dd28d32ce1837e4d267e358f1681f7643ff16b2aff40bb57f0` |
| moth | `cf524616e044b4c65e710f4922f6fcac4122f7f092619a305ed1d5eeea2a1158` |
| moth-tunnel-helper | `cf5667faaa4e3459ce41624bf40320b91fe0201505009c7607f9323e15d0cd64` |

After the owner approved MIT, both old packages failed the license comparison. The rebuilt CLI archive and signed app contain byte-identical copies of [LICENSE](../../../../LICENSE). Cargo metadata reports MIT across the workspace. The rebuilt CLI and helper matched the previously exercised binaries byte for byte. Source and crash results below refer to that earlier run.

Both archive pairs passed version, architecture, integrity and tamper checks. The CLI matched the helper pin. The menu passed bundle signature checks, isolated Launch Services startup and sequential peer operations. The disposable Homebrew simulation used local sources and a replacement revision for upgrade, rollback and removal. Public URLs, real Terminal interaction and installed tunnel setup remain open.

Use a fresh output and installation root for reproduction.

```sh
mkdir "$out/verified"
tar -xzf "$out/moth-0.1.0-macos-arm64.tar.gz" -C "$out/verified"
pair="$out/verified/moth-0.1.0-macos-arm64"
root="$PWD/$out/source-final"
CARGO_NET_OFFLINE=true scripts/install-macos-source.sh "$root"
for bin in moth moth-tunnel-helper; do cmp "$root/bin/$bin" "$pair/$bin"; done
python3 -B tests/fixtures/release_recovery.py "$pair/moth"
python3 -B tests/fixtures/release_recovery.py "$root/bin/moth"
cargo uninstall --root "$root" moth moth-tunnel-helper
```

D4/D5 partial. Both executables matched byte for byte. Installation refused an occupied root. After removal both were absent. A second install, version and byte comparison and removal passed.

## Proxy observations on both installations

- A11. For SOCKS5 and HTTP, three switching cycles each preserved generation on repeated selection and changed it on replacement. Independent peer receipts confirmed delivery. After each drain the daemon had 11 descriptors in each sample, no remaining children, snapshot or outstanding ownership and a reusable port. This short sample cannot establish long-term resource use.
- A4. Stopping the controlled peer made verification fail without a new receipt. Local readiness remained connected. Restoring the peer produced a fresh receipt in the same generation.
- A6/A14. After SIGKILL of the fixture daemon, process inspection found the worker and engine gone within six seconds. The listener could be rebound and the snapshot was gone. Status failed without a JSON success response. The refused socket retained its inode. Only the fixture owner removed that known private entry after checking cleanup. Explicit activation, delivery and shutdown then passed and the endpoint disappeared.

No inference about simultaneous worker loss, privileged tunnel recovery, physical networks, reboot, daily use or hosted CI follows from these runs. See [remaining tasks](tasks.md).

## Pinned-engine follow-up · 2026-12-17

Same local machine, Homebrew 7.0.20. Downloaded the upstream arm64 ZIP specified in Formula/moth-xray.rb. SHA-256 matched `233f0c66681cd0726f81a6b2b6ed6a5710869e312047b522e46ed53035bebd26`. The executable reported Xray 26.11.9 676eaf6, SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`. With that directory first on PATH the serial ignored suite passed, including the peer matrix.

- A9/A10. `cargo test --locked --test foreground interrupted` passed three cases. SIGINT returned 130 to the waiter during validation, ordinary down and daemon shutdown. Explicit down cancelled the held start. Another waiter joined an ongoing stop. Only shutdown removed the control endpoint.
- A12. `scripts/test-macos-menu.sh` with the licensed ZIP passed. The TUI staged a switch at a held validation barrier. A conflicting CLI activation failed. A same-target CLI request and a native Disconnect click overlapped. Both views converged on disconnected, the pending CLI failed, the listener could be rebound, no snapshot or outstanding work remained and daemon shutdown removed the endpoint.
- A4/A5. The archive recovery fixture passed with the pinned engine on both protocols. Pausing the peer failed ping while a direct HTTPS control still succeeded. After peer restart the same generation delivered again. A held request failed on switch. Killing the identified live engine after a verified request revoked readiness, released the port and snapshot, left no worker and allowed explicit recovery. Negotiation-time exit remains synthetic.

## First hosted candidate · 08014bacfc252726dead851e457ec65bea578559

[Actions acceptance run](https://github.com/nashabanov/moth/actions/runs/49935482345), macOS 26.7.3 (25G342), arm64, pinned upstream engine. The single-route job passed the Xray termination and helper interruption cases, including a replaced route. Ordinary UDP receipts resumed after teardown. The installation job observed both route families and DNS, denied incompatible callers, restored interface inventory after interrupted handoff, engine, daemon and helper loss and active removal, rejected a mismatched helper, replaced the installed image and removed it twice. These outcomes alone cannot establish full forwarding under route replacement.

Local Homebrew 7.0.20 with `MOTH_TEST_XRAY_ZIP` set to the verified upstream ZIP passed `tests/packaging/menu-formula.sh`. The staged CLI, menu-bundled CLI after separate CLI removal and reinstalled CLI after engine reinstall each passed SOCKS5 and HTTP recovery. Final removal left no tested executable or app. Only the staged source and local opt links were exercised. Repeating the licensed archive run also confirmed a late server write attempt did not replace the new generation's verification result.

The first [dual-stack job](https://github.com/nashabanov/moth/actions/runs/49935482345/job/153909741191) passed down, engine and helper loss, engine stall, link loss, gateway replacement and carrier loss with restored delivery. **A14 failed.** After insertion of an unscoped physical host route, capture contained a fresh direct UDP label whose send completed before a subsequent connected sample. The positive control was present. Helper removal and final runner cleanup ran, but this case failed before its normal per-case delivery recheck. Keep finding 02 open.

The helper previously waited for an external routing inventory even when the notification itself identified a conflicting host route. The new regression failed before the immediate revocation check and passed after it. This narrows the observation window. It cannot make route installation and readiness notification atomic. The rig now reports counts and checks post-drain restoration before applying the same zero-direct criterion.

On the local Mac, the licensed archive passed the named workflow and all 127 cases of `python3 -B tests/fixtures/profile_peer.py PATH_TO_CLI`. A fresh extraction using a private catalog and loopback VLESS link passed the README edit, up, status, ping and TUI quit sequence. An incompatible PATH entry failed with version guidance. After active daemon shutdown and extraction into a second directory the catalog was byte-identical, fresh delivery worked and removal released the socket and port. A fresh locked source install at ab2c6cc matched both archive binaries, passed recovery on both protocols and uninstalled both executables. Cargo retained two metadata files and an empty bin directory.

The [package rig](https://github.com/nashabanov/moth/actions/runs/49935487043/job/153909757841) used macOS 26.7.3 arm64, the candidate Git revision in a local tap, an internally built archive and a locked Cargo installation. Each passed helper enrollment, detached forwarding, capture, ordinary path restoration, interrupted service upgrade and removal. Cargo uninstall of the protected service reported uncertainty once. After the rig checked the partial installation, one explicit retry succeeded. The job, plist and protected directory were absent. The trace does not isolate which removal operation failed. The package job exercises down only.

## Helper revision · da5c79da98aba0301febe36eaf45728a5cdec779

[Installation trial](https://github.com/nashabanov/moth/actions/runs/49936566784/job/153913473354) passed, including the new interrupted tunnel waiters. After acquisition SIGINT returned 130 while the gated engine stayed alive. A second interrupt stopped waiting during drain. Another down completed and the engine and acquired interface disappeared. The host restored its interface inventory.

Local rebuild using the same commands with output directory `target/qualification-0.1.0/da5c79d` passed checksum and tamper tests, matched source installation, removal, the menu and competing-client workflow, Quick Start, recovery with late reply and the installed 127-case matrix. These hashes identify this sample before any further documentation edits.

| File | SHA-256 |
| --- | --- |
| CLI tarball | `ea3855ebbb1c226f3c8814ce74ef2f2f636ded8d75eca96a24c38d8670515973` |
| Internal menu ZIP | `ecb624d4cd14461f3d8aa4fc487ff2624f8249be7d811285e7ed869686ea8ecc` |
| moth | `e30cb2857345b198395b81051fe1a7dfb138b4dfadaba60d55c9c580e0269cd1` |
| moth-tunnel-helper | `5909704edc3d1319c7391a5d7b02d77060625a706eb6df46627151812e1158d4` |

The [expanded rig at ab2c6cc](https://github.com/nashabanov/moth/actions/runs/49935909406/job/153911213568) reproduced A14. Before that failure it verified CLI rejection, TUI tunnel guidance and disabled menu bridge actions with the same serving generation. The latest log retained engine and helper failures after cleanup despite a previous same-name proxy failure. Killing the serving daemon made control unavailable. Independent checks found both worker and engine gone, the endpoint preserved and delivery and network inventory restored.

In a [separate interruption run](https://github.com/nashabanov/moth/actions/runs/49935909406/job/153911213424), down completed before the observer sampled disconnecting. The fixture now acknowledges TERM from its gated engine before SIGINT to the waiter. The first [da5c79d dual-stack controller](https://github.com/nashabanov/moth/actions/runs/49936566784) timed out while the Mac was queued. It produced no route verdict. The [ordinary CI](https://github.com/nashabanov/moth/actions/runs/49936509064) passed with 82.18% workspace line coverage.

## Follow-up on P0 02

On [04fb247](https://github.com/nashabanov/moth/actions/runs/49938452643/job/153919941305), the first change to host route handling **failed** the same criterion. Physical capture found 5 direct datagrams among 28 sends before the last of 37 confirmed ready samples. The direct positive control was captured. Ordinary delivery and the baseline inventory returned after drain.

Local regressions then demonstrated that a queued conflict could wait behind a routing inventory, a gateway host event with no interface index fell through and the worker could still see an open lease as resolver teardown began. Each failed before the corresponding change. The helper now processes bounded batches, invalidates unconfirmed ownership of a new unscoped gateway host route and signals loss before releasing the resolver. These observations establish ordering defects without identifying which contributed to a specific packet. Each of three new route trials must independently restore its baseline and show zero direct labels before the last ready sample.

## Hosted route retest

**ae2e9dd12bebb9088153ccb00d111f35c90bbf8b** · macOS 26.7.3 (25G342), arm64, pinned Xray 26.11.9. [Full dual-stack job](https://github.com/nashabanov/moth/actions/runs/49939999560/job/153925265482). Reproduce with the dual_stack input of macos-utun.yml on this revision.

| Independent session | Ready samples | UDP sends before final confirmed ready sample | Direct labels from those sends | Physical positive control after revocation | Baseline delivery and inventory |
| --- | ---: | ---: | ---: | --- | --- |
| 1 | 19 | 22 | 0 | Captured | Restored |
| 2 | 23 | 26 | 0 | Captured | Restored |
| 3 | 26 | 22 | 0 | Captured | Restored |

A14 passed the predeclared sampling rule on this rig. No continuous packet-blocking guarantee follows. The same job passed down, engine and helper loss with retained history, loss of the forwarding daemon, stall, link, gateway and carrier changes. A live TUI directed disconnect to the tunnel CLI, proxy mutations failed and the menu bridge disabled the actions. Native proxy competition was tested separately. Physical Wi-Fi and reboot remain unverified.

[Installation first attempt](https://github.com/nashabanov/moth/actions/runs/49939999560/job/153925264841) passed gated interruptions and active uninstall. The first uninstall after a replacement reported an uncertain outcome with the plist and both images still present. The cleanup handler reported success. Preserve the failure in the record even if a clean rerun passes.

Local release builds from this revision passed the CLI and menu pair tests, native workflow, synthetic Quick Start, 127 installed CLI peer cases, source binary comparison, both proxy recovery runs and source uninstall. Executable SHA-256 values were `5fea65083f7c3f4b8830abd6a64cb0654658fa8130958d684a9600438f759a6c` (CLI) and `bdb1e4fb98a4a56d571d6b7888db2e01ebc8f6976e40ce4b34640c5902555dc7` (helper).

[Package rig at ae2e9dd](https://github.com/nashabanov/moth/actions/runs/49940318861/job/153926364800), macOS 26.7.3 (25G342) arm64. Staged Homebrew CLI, archive and source observed 275, 188 and 189 outer TCP packets respectively, zero direct test DNS, HTTPS, echo or experimental protocol packets, restored delivery, interrupted upgrade recovery and verified removal. This run needed no explicit retry. Two earlier package rehearsals required intervention, once during uninstall and once during [Homebrew setup](https://github.com/nashabanov/moth/actions/runs/49938519328/job/153920174927). Their cause remains unconfirmed. The public tag, draft asset pair and live tap were never used.

After revising operator guidance, the local CLI tarball SHA-256 was `71e51c6849d6c13c9f03b0a9ddcfc907fef8cacc9bb885f15f1c5d1492d5f103` and the internal menu ZIP SHA-256 was `d521b5b42f73912650bda7b4ee6a816316d1ee39b5848475fbad8fb8998adb69`. Both archive checks and native launch passed. The CLI and helper were byte-identical to ae2e9dd. No public checksum can be inferred.

[Ordinary branch CI](https://github.com/nashabanov/moth/actions/runs/49939576940/job/153932754702) passed on ae2e9dd after a runner queue cancellation. The installed-engine suite passed and combined Rust line coverage was 82.31% against the existing 80% minimum. Local formatting, locked build and tests, workspace boundary check, strict Clippy, seven unprivileged Python tests and strict OpenSpec validation passed. Changes after this SHA were limited to documentation and evidence. Repeat CI on the squash commit before tagging.

The [clean installation rerun](https://github.com/nashabanov/moth/actions/runs/49939999560/job/153939452725) on the same SHA passed interruption, active uninstall, image replacement, uninstall and repeated uninstall. The [complete helper workflow](https://github.com/nashabanov/moth/actions/runs/49939999560) finished green. The prior uncertain uninstall remains an intermittent observation with documented recovery, not a proven fix.
