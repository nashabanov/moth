# Release readiness audit · 2026-12-17

**2026-12-25 · Gate A and Gate B passed for the rehearsal of 23ee497. No release was published.** See the [current decision](release.md) and [review evidence](verification.md#gate-a-review).

## Historical status before RC qualification

- 01 passed the local daemon-loss regressions and both installed proxy runs. Repeat on the frozen build. Independent worker loss remains unqualified.
- **02 reproduced on the [dual-stack rig](https://github.com/nashabanov/moth/actions/runs/49935482345/job/153909741191).** A direct UDP send preceded a confirmed ready sample. The [ae2e9dd retest](https://github.com/nashabanov/moth/actions/runs/49939999560/job/153925265482) passed three independent replacements. Close 02 for the sampled rig only. Continuous kernel isolation remains unproven. 03 requires outstanding physical and controlled trials. 04 passed staged CLI channel cycles. The [follow-up](verification.md#candidate-follow-up--2026-12-18) covers an isolated menu-only prefix and Terminal automation. D2 passed on the existing account with isolated data and a [scoped permission reset](verification.md#d2-terminal-permission--2026-12-24). Public sources and exact draft bytes remain pending. 05 was removed from v0.1.0 by the owner. The [optional log](dogfooding.md) is outside release acceptance. 06 has CI on 697cc66, local archives and draft copy. Repeat on the final SHA before requesting tag authorization.
- 07 and 08 passed synthetic and live tunnel checks. 09 reproduced an uncertain uninstall with verified recovery. See the operator instructions and keep the original failure cause open. 10 has corrected scope and the owner approved [MIT](../../../../LICENSE). Defer 11 and 12.

## Initial audit before stabilization

Review base `185cb07f459374c47c40014a9e13261441846f5c`. Paths below are repository-relative. This is a contract and evidence audit. A missing result blocks a required claim without proving a runtime bug.

On macOS 27.0.1 (26A434) arm64, `cargo fmt --check`, `cargo build --locked`, `cargo test --locked` and `python3 scripts/check-workspace.py` exited zero. The sandbox first denied socket operations in tests/daemon_cli.rs. The complete ordinary suite passed outside it. Ignored engine cases, AppKit, privileged jobs, real installs, hardware and daily use were not run here. No remote CI verdict inferred.

## P0 · release blockers in order of investigation

| ID | Contract and concrete evidence | Required disposition |
| --- | --- | --- |
| 01 | **Unmanaged survivor risk.** [Crash study](../2026-11-28-macos-crash-recovery/results.md) at 38d656a found a child, listener and snapshot after connected daemon SIGKILL. The fixture owner cleaned up. tests/foreground.rs `explicit_control_preserves_socket_after_owner_crash` kills an idle daemon. daemon-control requires preserving unverified entries. | Run A6/A10/A14 with current named sessions, real engine and separate owner inventory. A refused socket diagnostic alone cannot close this. Block on an unmanaged survivor even if the fixture can remove it. Preserve uncertain resources and review any ownership fix separately. |
| 02 | **Tunnel fallback evidence.** macos-system-vpn forbids direct application fallback while ready. [RIG.md](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md) labels more-specific route replacement unverified. ci_full_tunnel.py lines 425–429 runs only down in package mode. The passing seven-case abb9e17 record predates the extra case. | Require separate full rig including A14, correlate sends with status and capture. Any demonstrated fallback while ready is a defect. |
| 03 | **Recovery gaps.** session-observations explicitly defers physical sleep. [Network study](../2026-11-28-macos-sleep-network-changes/findings.md) measured loopback. RIG.md measured guest link, gateway and Ethernet carrier. ci_lifecycle.py uses a gated worker for interruption. Neither the seven-case list nor that fixture establishes reboot, physical roam, full forwarding on daemon loss or simultaneous native mutations. | Complete A3–A7 and A9–A14 on the candidate. A1, A2 and A8 remain unverified outside 0.1.0 acceptance. No automatic restart assumption. |
| 04 | **Package identity and removal.** [Menu acceptance](../2026-12-12-implement-macos-menu-bar/acceptance.md) used a local clone and substituted build dependency. ci_packages.sh rewrites the CLI URL. RIG.md records 67673a8 and one explicit setup retry. Formula/moth{,-menu}.rb require v0.1.0. | Complete D1–D5, including reinstall, recorded uncertainty handling, then exact public tag and draft verification. Public checks block publication only. |
| 06 | **Candidate, documentation and artifacts.** .github/workflows/ci.yml runs on pushes/PRs, macos-utun.yml is filtered and release-macos.yml runs on tags. GitHub-generated draft notes alone omit the required handoff. No tracked CHANGELOG.md or release notes at the audit SHA. | Verify the exact candidate jobs, deliver the [public copy plan](public-docs.md), then verify asset bytes, digest files and draft contents before publication. |

## P1 · resolve before release or record a justified disposition

| ID | Evidence and consequence | Smallest next step |
| --- | --- | --- |
| 07 | **Conflicting disconnect guidance.** crates/moth-tui/src/terminal.rs:243–257,570–572 offers Disconnect and submits Request::Down. crates/moth-daemon/src/lib.rs:95–100,380–396 reserves this for proxy use and rejects it during a tunnel. src/menu.rs:59–78 disables those controls. macos-menu-bar MB-004/007 uses general connection language while docs/menu-bar.md assigns tunnel control to CLI. | Reproduce A12 with an active tunnel, check the actual message. If misleading, test and correct guidance to use `moth tunnel down`. Keep the existing CLI authority. Escalate false success to P0. |
| 08 | **Failure visibility after release.** Admission::snapshot and Host::track_tunnel in crates/moth-daemon/src/lib.rs return to the proxy snapshot when ownership empties. ci_full_tunnel.py:365–390 checks for no tunnel or outstanding kinds, without asserting the surviving failure explanation. The proxy activation path uses staged_with_history while TunnelUp uses Controller::with_runner(tunnel::run) directly (lines 412–435). The broad connection-logs requirement warrants checking whether an older proxy attempt can be mistaken for the latest tunnel failure. | Trace A5/A7 after release, including a prior failed proxy and offline logs for the same name. Distinguish cleanly disconnected from stale or misleading attribution before deciding on a fix. Do not impose proxy failure retention on the tunnel. |
| 09 | **Install ambiguity.** RIG.md documents interrupted removal at 2e176fa and uncertain setup at ff70edc. ci_packages.sh checks two possible protected images before one retry. README omits that recovery branch and removal order for a menu-started daemon. macos/MenuBar/Bridge.swift:27 appends keg paths after inherited PATH. | Test intervention and engine shadowing in D1–D3. Document inspection and safe stop conditions. No blanket retry or automatic deletion. |
| 10 | **Scope drift.** docs/baseline.md still excludes privileged networking and GUI from MVP. docs/research.md and macos-platform-acceptance describe deferred work while RIG.md records limited later results. docs/share-link-matrix.md calls 28 cases the initial release, then records 62 plus 65 option cases. | Date the historical scope, link measured combinations, keep exclusions explicit. docs/baseline.md leaves distribution licensing to the owner and the root has no LICENSE. Obtain an explicit distribution decision before making licensing claims. |

## P2 · safe to defer

- **11** Browser menu launch failed Gatekeeper in the archived menu retest. release-macos.yml stages only CLI assets. Keep the ZIP internal and defer public ZIP and notarization.
- **12** Tailscale split DNS and exit-node combinations in macos-platform-acceptance lack acceptance here. RIG.md and archived VPN tasks §4 do not establish Intel or full routing on macOS 27. Exclude these claims. Keep excluded transport rows in docs/share-link-matrix.md out of scope.

## Remaining contract coverage

| Current specifications under openspec/specs | Evidence and limits |
| --- | --- |
| connection-profiles, cli-presentation | tests/editor.rs, tests/profiles.rs, tests/terminal_surface.rs and tests/fixtures/profile_peer.py cover editing, selection, rejection and peer cases. Repeat the installed matrix on the candidate. Legacy managed entries become static copies in crates/moth-profiles/src/catalog/named.rs. |
| profile-latency, session-observations, terminal-dashboard | tests/fixtures/verification_workflow.py exercises terminal and verification flows. A3–A4 and A11–A12 supply missing cross-event evidence. |
| connection-logs, user-diagnostics | crates/moth-daemon/src/history.rs, tests/terminal_surface.rs and tests/daemon_cli.rs cover retained and rejected input. Check redaction and actionable guidance through failures A5–A14. |
| connection-lifecycle, daemon-control, macos-menu-bar, macos-system-vpn, macos-platform-acceptance | See findings 01–09 and [matrix](acceptance.md). No evidence justifies merging controllers or packaging systems. The actionable complexity is divergent client controls and separate test modes with different case lists. |

Open diagnostics work is outside this freeze. The prioritized [tasks](tasks.md) convert gaps into observations before any defect-specific patch.
