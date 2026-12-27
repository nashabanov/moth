# 0.1.1 candidate verification — 2026-12-26

Working tree based on 8bac5d9. Apple silicon, macOS 27.0.1 (26A434), Homebrew 7.0.20. No tag or published 0.1.1 assets. Local trials cover proxy and packaging behavior. Hosted trials are listed separately. See [remaining evidence](tasks.md) before any release decision.

## Engine discovery and recovery

The 0.1.0 tap formula, built from e924067 in a disposable prefix with the verified keg-only engine, reported missing Xray when connecting a synthetic profile from a process with only the four system bin directories on PATH. The adapter regression initially returned MissingBinary despite a valid opt link. The corrected resolver passed the same test. CLI and log checks failed against the earlier guidance and passed after the messages changed.

Checked shared Fault::guidance consumption in transport IPC, the terminal dashboard, menu bridge and daemon history. The locked tests covered old daemon negotiation, a refused private socket, invalid configuration, missing and unsupported engines and interrupted removal. The hosted installation test exercised helper replacement and digest refusal.

Use the upstream arm64 ZIP from Formula/moth-xray.rb. Archive SHA-256 `233f0c66681cd0726f81a6b2b6ed6a5710869e312047b522e46ed53035bebd26`, extracted Xray 26.11.9 SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`.

```sh
MOTH_TEST_XRAY_ZIP="$archive" tests/packaging/menu-formula.sh
bash tests/packaging/formula-cache.sh e9240673bcda36795672f0e02e859e12e4a4bd4d
```

The first command substitutes the working checkout and workspace version in a temporary Homebrew tree. The menu launched via Launch Services with a separate catalog. Both the CLI and embedded client, then a reinstalled CLI, connected without putting the engine on the daemon PATH. Adding a rejecting PATH candidate before a switch preserved the original generation and a fresh HTTPS receipt. Removing it allowed an explicit switch. In each SOCKS5 and HTTP trial, three drain cycles yielded 11/11/11 daemon descriptors. The fixture verified independent origin receipts, peer stall and loss, engine and daemon loss, explicit recovery, process exit, socket and snapshot cleanup and listener reuse. The fixture removed its private kegs and checked the shared dependency lifetime. The separate Git cache control resolved **the existing public pin** on cold and stale caches for both clients. Both controls also passed with candidate 5ee7ba1.

## Local packages and checks

Run the [development checks](../../../../docs/development.md) with the verified binary directory first on the fixture PATH. The baseline and four installed-engine tests passed together with 83.58% workspace line coverage using cargo-llvm-cov 0.9.4. The first coverage trials exposed a held test port and a transient WouldBlock after dropping a fixture lock. Explicitly releasing these test resources resolved both in the repeat. Production DNS cleanup is unchanged.

Local distribution hashes below identify these builds only. Recompute after any rebuild.

| Asset | SHA-256 |
| --- | --- |
| moth-0.1.1-macos-arm64.tar.gz | `1fb58023b1a879e35b9a6402cb3e2d0a31a30146ed0e515d64ab0561759cfd1b` |
| Moth-0.1.1-macos-arm64.zip | `fa636c37aca97a21c4dfbf6413a8bd0b046202d1db7aa4d942edc81b1f1c97fe` |

Both package checks rejected altered copies. The CLI archive passed architecture, embedded helper, version and offline link checks. The packaged menu passed signature checks and `scripts/test-macos-menu.sh` with its local peers. The extracted CLI and a separate Cargo install from `scripts/install-macos-source.sh` passed `python3 -B tests/fixtures/release_recovery.py PATH_TO_CLI` with the same drain counts. Cargo removal eliminated both test executables.

Preview images came from a live Ghostty window and the AppKit companion's actual menu opened by an isolated test launcher with the same running daemon. Only synthetic profiles and loopback peers were used. The screenshots exclude the desktop. Metadata was stripped and the session was disconnected. The small mark comes from the existing connected icon.

## Hosted rehearsal at 9bcf4bb

[Full CI](https://github.com/nashabanov/moth/actions/runs/51870188762) passed both jobs including installed Xray, helper receipts and 82.93% line coverage. Local format, locked build and tests, Clippy, workspace checks and strict OpenSpec validation passed.

Downloaded the [macos-arm64 artifact](https://github.com/nashabanov/moth/actions/runs/51869801783) and repeated both packaging checks and the menu smoke test on macOS 27.0.1. The extracted CLI passed the same recovery drill for both protocols with 11/11/11 descriptors and verified cleanup.

| Actions asset | SHA-256 |
| --- | --- |
| moth-0.1.1-macos-arm64.tar.gz | `bde21dd781bc239c551e07b893e1e429a6ce688b924b93b52b6cc26cec611c47` |
| Moth-0.1.1-macos-arm64.zip | `19deaf8fb59c42df6b54149c2895e84099bd484bb8d8291e0e95b8f2ef1bb9cf` |

On the [isolated macOS 26 rig](https://github.com/nashabanov/moth/actions/runs/51870367268) helper installation passed interrupt, process loss and uninstall trials with drained ownership and restored interfaces. The dual-stack run observed fresh IPv4 and IPv6 TCP and UDP receipts and restored delivery and inventory after link loss at startup and during pending requests with SOCKS5 and HTTP.

The single-route job also verified UDP echo, child reaping after SIGTERM and SIGKILL and restoration by a successor after interrupted handoff, addressing, engine, route, echo and replaced-route phases.

The same rig verified admission after interrupted removal, rejection of a second runtime while the first remained usable, worker, engine and helper failures, remote stall and loss, gateway changes and three route replacements. For each replacement, zero direct datagrams were seen before the last confirmed ready sample, the positive control was captured and baseline inventory and ordinary delivery returned. Sampling does not establish continuous isolation.

The [separate package run](https://github.com/nashabanov/moth/actions/runs/51870398034) staged the exact source pin in the runner tap. Both client caches resolved 9bcf4bb on cold and stale installs. Menu-only launch and reinstall passed. Homebrew source formulas, the extracted CLI and the locked Cargo install passed proxy and tunnel qualification before and after reinstall. The Homebrew client ran with only system bin directories on PATH. The other channels used the supplied verified engine. Fresh resolver observations, peer receipts, physical capture and restoration checks passed. The fixture removed the enrolled service and test installs. The alternate helper image was a debug build of this revision, so this does not establish a 0.1.0 upgrade.

### Homebrew rehearsal

Homebrew 7.0.21, arm64 Tahoe, /opt/homebrew. Source and disposable tap HEAD were both `9bcf4bb1268071a2d2dc779a941c3e0d01e7aef5`. The [first run](https://github.com/nashabanov/moth/actions/runs/51867976913) required a bottle for an absent dependency during --build-bottle. Preinstalling and testing the pinned upstream binary resolved it. The [next run](https://github.com/nashabanov/moth/actions/runs/51868129681) lost client formula trust on removal. Restoring trust for those two formulas on the disposable builder allowed both local pours.

| Bottle (0.1.1, arm64_tahoe, rebuild 0) | Cellar | SHA-256 |
| --- | --- | --- |
| moth | any_skip_relocation | `e5d6a7ba1d03448ddadae3ad49fd83cc93e2fced640e7093172de984b34ad09a` |
| moth-menu | /opt/homebrew/Cellar | `1efd02c62c8a79ac722164234b80094765689aa58ac208947fa83d0a25cfd37e` |

Both receipts reported a pour. Formula tests, helper digest, app signature, version, architecture and both client recovery drills passed with the keg-only engine and 11/11/11 descriptors for each protocol. This was an explicit local file install on a builder with Rust.

Downloaded homebrew-arm64 from run 51869801783. Regenerated both layouts per the [review procedure](../../../../docs/development.md#homebrew-bottle-review). The SHA-256 of review.json was `22a99085bf5b71a15ef52c13000607687a200cfd9ef64ee8d23facd19ab0b993`. Verified index, manifest, config and layer digests and sizes, exact layer bytes, descriptions, source link, revision and versions. An incorrect review digest failed. Applying and reversing tap.patch in a disposable copy returned a byte-identical Formula directory. The working tap pins remain at 0.1.0.

On the local Mac, unpacked both bottles into an isolated directory and used the release_recovery.py synthetic peers with the verified engine on PATH. Started a private daemon with the CLI, connected office, then used the menu's embedded client to request office again, compare the generation and ping. Switched to home and verified fresh receipts through both clients. Repeated in reverse order for both SOCKS5 and HTTP. All four trials drained the listener, child processes and daemon socket. This covers the two command binaries, not Launch Services permissions.

## Outstanding release gates

The signed-out repository showed Releases and no About description, URL or topics. Packages was absent from the returned sidebar. The API showed Issues and Projects enabled, Wiki and Discussions disabled. Leave settings to the [owner checklist](design.md#manual-github-settings-checklist--owner-approval-only).

Registry failures and partial writes were simulated offline. No registry writes, anonymous pulls or package page checks were performed. Clean installation without Rust, default selection, bottle upgrade and removal in both orders, unmatched-target fallback, interactive permission prompts and GUI cold starts across different PATH values still need independent evidence. The hosted link-loss results cover only the stated triggers. Physical sleep, roaming, reboot and the full manual transition matrix remain unverified. **NO-GO for publication.**

## Final presentation pass — 8a4c29b

Product revision `8a4c29b79b2a05d9e3c7f9efa5427c9d5aeda6f1`. The follow-up evidence commit changes only this record and the task ledger. The candidate is a branch build. No tag, release, registry write, public tap update or repository setting change is part of this review.

### Passed on this candidate

- Local arm64 macOS 27.0.1 with the verified 26.11.9 engine above. Formatting, locked build, Clippy with warnings denied, 240 baseline tests, four installed-engine tests, seven Python helper contracts, five offline bottle tests, workflow assertions, actionlint, workspace boundaries, links and strict OpenSpec validation passed. See the [reproduction commands](../../../../docs/development.md).
- Initial rendering tests exposed an unstyled header, lost latency and truncated quit hint. TestBackend coverage includes 500 profiles, narrow layouts, Unicode, edited and removed revisions, pending checks, failures, missing measurements and monochrome selection. A first capture showed request time in one view and total time in the other. The dashboard now reads the same retained total as the menu via the existing passive poll. A mismatched completion second or revision suppresses the number. Ordinary status remains the fallback for an incompatible reply.
- Built and checked both local archives with the commands in task 5.2. Ran `MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh "$zip"` with the local test peers. Launch Services, Terminal launch and restoration, native checkmark, menu actions, shared-session switching and disconnect passed. The test accounted for origin requests before and after explicit checks and confirmed release of the listener and control socket. Native accessibility labels and icon appearances were checked programmatically. This does not establish a fresh permission prompt, denial or a spoken VoiceOver session.
- Captured Ghostty and AppKit from a single private daemon, synthetic home, lab and office profiles and one explicit HTTPS check through the loopback peer. Both showed the same 15 ms total. Inspected both PNGs and disconnected. Re-rendered the existing AppKit vector mark at higher resolution. Verified all four badge images and destinations. Reviewed GitHub's returned README article and styles locally in WebKit at 375 and 820 pixels in light and dark themes. No horizontal overflow. The dashboard occupied 343 and 788 pixels respectively. The menu retained 249 pixels. Phone users may need to enlarge the terminal image.
- Downloaded [macos-arm64](https://github.com/nashabanov/moth/actions/runs/51875939937), repeated both package checks, native smoke test and extracted CLI recovery drill. SOCKS5 and HTTP each drained three times with 11/11/11 daemon descriptors and passed late reply, peer stall and loss, engine and daemon loss, explicit recovery and teardown.

| Actions artifact at 8a4c29b | SHA-256 |
| --- | --- |
| moth-0.1.1-macos-arm64.tar.gz | `0693c0829ad8252344799a77da7b58cc0f287f2629663986c29c7dd1373ac2ef` |
| Moth-0.1.1-macos-arm64.zip | `510a2b7ddf5997cf7b0461ae96e3876dfa3c4e58663885b366b4d2cc2480587e` |

### Local installation evidence at 8a4c29b

On Apple silicon macOS 27.0.1 with Homebrew 7.0.20, extended the disposable menu-formula trial locally with the 0.1.0 formulas and e924067 checkout. Used one private catalog and one persistent loopback peer. Installed both old clients, replaced both opt targets with the candidate and then restored the old pair. Each CLI connected the original office profile, delivered a separate HTTPS receipt and stopped the daemon. Only 0.1.0 needed the explicit engine path. The earlier attempt that regenerated the peer invalidated its saved configuration. After fixing the fixture and a Ruby cleanup scope error, the full repeat verified removal. The normal formula fixture also passed menu-only launch, both removal orders, dependency replacement and the reinstalled CLI recovery drill.

A second disposable prefix exercised real Homebrew installation commands using the same immutable Git revision and verified Xray ZIP via local URLs. The CLI used `--build-from-source`. For the menu, a synthetic Intel-only Ventura bottle entry with a nonexistent local URL exercised a missing target. Both receipts reported source builds of 8a4c29b. This was a nonstandard prefix with `--ignore-dependencies` and an explicit build-only path to the host Rust toolchain after the isolated builder could not find Cargo. It does not qualify clean dependency resolution. Homebrew automatically tapped core while inspecting Rust availability. Confirmed the new tap was unchanged and removed it after making the test copy.

A fresh zsh login with only the test prefix and system bins found no Xray. Used an isolated editor and catalog, then up, status, ping and a separate curl request with a per-command SOCKS proxy. The controlled HTTPS origin observed both requests. lsof matched the listener to the keg-only engine. Down and daemon shutdown released the socket and listener. The tap URL, dependency provisioning and scripted editor are substitutions for an unmodified end-user installation.

The fallback menu passed signature and Launch Services checks, native activation with a system-only PATH and independent receipts via `MOTH_TEST_HOMEBREW=1` in tests/menu/workflow.py. Both source clients passed the keg-only recovery drill. Removed menu first, confirmed CLI version and engine availability, removed CLI and engine and checked opt paths, command and helper absence. Removed the private prefix.

### Hosted checks and staged bottle integrity

[Push checks](https://github.com/nashabanov/moth/actions/runs/51875939951) and [full CI](https://github.com/nashabanov/moth/actions/runs/51875953613) passed. Coverage was 9,789 of 11,753 lines (83.29%). [Archive and bottle rehearsal](https://github.com/nashabanov/moth/actions/runs/51875939937) passed with draft and promote skipped. Homebrew 7.0.21, arm64_tahoe, rebuild 0, same candidate source and private tap HEAD. Both local pours and recovery trials passed on a builder with Rust.

| Bottle | Cellar | SHA-256 |
| --- | --- | --- |
| moth | any_skip_relocation | `dd60ddbbc8663e33b94e3cd193e3ad2686462bd61dff5a51b0cd9b9d0b46f6c7` |
| moth-menu | /opt/homebrew/Cellar | `eaf7a79f2660f56e9d378bb3806589dc071b2b013de078caffbbe2478fd07386` |

Regenerated the downloaded OCI pair and verified review.json SHA-256 `5f115ff9e71e7953de14d22e5eb0d05d1f671aeaeee3ddb9a160a4b5fb29735f`. An incorrect review digest and an altered bottle each failed. Reversed the generated patch in a copy and compared all formula bytes. As in the previous trial, the extracted clients shared a private daemon in both orders, with exact generation reuse, origin receipts and drain for SOCKS5 and HTTP on the verified PATH.

Homebrew 7.0.20 FormulaInstaller selection on arm64 macOS 27 with the staged patch resolved arm64_tahoe for both clients and suppressed pouring for explicit source. This was an offline decision check. The developer Ruby command reloaded global.rb with the ARM default prefix missing and initially inferred /Cellar. Restoring the standard /opt/homebrew default in that subprocess matched both tag digests. This does not establish a default pour or qualify a new target.

### Interruption evidence

[First dual-stack job](https://github.com/nashabanov/moth/actions/runs/51875956362/job/160383839886) on macOS 26.7.3 (25G342) passed two route replacements with baseline restoration. At 01:24:47 UTC the third trial completed direct controls and tunneled IPv4 TCP/UDP and IPv6 TCP. Before the third route mutation, the IPv6 UDP read timed out (ci_full_tunnel.py:422, rig.py:118, two-second deadline). The guest transcript ended after the matching IPv6 TCP receipt. No corresponding UDP receipt or completed restoration assertion was observed for that attempt. Cause unknown. The tunnel implementation and trial are unchanged since the earlier successful candidate. No deadline, retry, assertion or acceptance requirement was changed.

### Earlier results that still apply

The earlier missing-engine reproduction, cache controls, fault tests and offline registry failure simulations remain useful because the presentation pass changed no resolver, installer, uploader, ownership logic or protocol. They cannot establish final binary identity. Earlier hashes, route counts, package runs and screenshots remain historical. Repeat affected trials after any code, formula, target or packaging change.

### Hardware and outstanding evidence

No clean Apple silicon Mac or prepared guest without Rust was available. The hosted builder has Rust. Require both default pours from the exact reviewed pair, version and receipt checks, no Rust before or after, upgrade from 0.1.0, reinstall, profile continuity, independent removal, clean login and GUI first-use trials on the target. Repeat permission prompts and denial on a disposable account. Test sleep/wake, controlled Wi-Fi roaming and active reboot with independent observation per the [manual checklist](tasks.md#manual-regression-checklist). The earlier physical exemption applies to 0.1.0 only.

### Publication or owner decisions

A read-only environments query returned no configured environments. Require a reviewed main-only homebrew-packages environment and the [documented permissions](../../../../docs/development.md#homebrew-bottle-review) before any registry operation. Builds have read access. Only protected promotion should have packages write, actions read and contents read. The branch manifest is not eligible for promotion. Require the exact approved main build ID and digest. Registry linkage, versions, visibility, unauthenticated downloads and clean installs from a staged tap require separate approval and actual publication. Promote both formulas together only after verification, then check the public tap. A partial upload must leave the prior pins intact.

The public repository still has no About description, URL or topics. Issues and Projects are enabled. Wiki and Discussions are disabled. The [manual checklist](design.md#manual-github-settings-checklist--owner-approval-only) remains with the owner. No settings changed.

### Inherited limits

Keep Intel, full system routing on 27.0.1, competing VPNs, simultaneous worker and daemon loss, continuous isolation during route changes and notarized menu distribution outside verified claims. No new patch gate or waiver is proposed. Staged evidence cannot replace the remote RC, Gate A, stable tag checks or Gate B.

### Freeze decision at 01:33 UTC, 2026-12-26

The initial installation and single-route jobs passed. The [package rig](https://github.com/nashabanov/moth/actions/runs/51875959177) and [full retry](https://github.com/nashabanov/moth/actions/runs/51877262622) were still running when observation ended. Both controllers and the retry installation passed. The retry single-route job was queued. Neither running workflow is counted as a pass. Review the final results and investigate any repeated loss before clearing the freeze. No product regression has yet been confirmed.

Hold merge pending review of the interrupted trial and both remaining workflows. Do not promote GHCR, change the public formulas, create the stable tag or publish the release. Separate owner decisions are required. No branch build authorizes any of those steps.

### Follow-up on the frozen product revision

The [package run](https://github.com/nashabanov/moth/actions/runs/51875959177) completed successfully on macOS 26.7.3 (25G342). Both client formulas resolved 8a4c29b with cold and stale caches. Menu-only launch and reinstall passed. Staged Homebrew, extracted archive and Cargo installs each passed proxy and tunnel tests both before and after reinstall, with forwarding, capture and restoration checks.

The [first full retry](https://github.com/nashabanov/moth/actions/runs/51877262622/job/160388038884) completed all three route replacements. There were 26, 19 and 18 sends before the last confirmed ready samples, zero direct observations and positive controls on all three. SOCKS5 and HTTP link-loss tests restored delivery and inventory. The initial UDP timeout did not recur. Final `moth tunnel uninstall` exited 1 with an unverified outcome. The job did not capture the privileged installation inventory needed to resolve that outcome. The independent installation job passed. GitHub cancelled single-route before assigning a runner due to arm64 capacity. The original single-route job passed on the same SHA. Neither event is classified as a confirmed regression.

At 01:41 UTC the [additional unchanged full run](https://github.com/nashabanov/moth/actions/runs/51878524426) was waiting for macOS capacity. No pass is inferred. Inspect final uninstall and independent cleanup evidence before clearing the hold. A new runner cannot establish what remained on the previous host.

| Decision | Disposition | Remaining requirement |
| --- | --- | --- |
| Merge | HOLD | Review the pending run and resolve the unverified helper outcome. |
| GHCR | NO-GO | Protect the environment, qualify clean matching pours and approve the exact main build. |
| Tap | NO-GO | Verify both published versions, anonymous access and default installation before changing pins. |
| Stable tag | NO-GO | Complete remote RC and physical evidence, release copy and Gate A. |
| Public release | NO-GO | Verify tagged CI, installations, exact CLI draft bytes and Gate B. |

The evidence commits do not change product inputs. Rerun full CI on the selected release revision. A settings, merge, tag or publication decision must identify the action and target separately.

## Owner decision at archive, 2026-12-26

The owner directed integration of release/v0.1.1 at `4419f9c` into main, closure of this change and a fresh qualification on main. This supersedes the merge hold. The owner also authorized repository configuration and preparation of GHCR and tap promotion under their existing verification gates. Tagging and GitHub Release creation remain excluded. Closure supplies no missing test results. Tasks 3.4, 5.3, 5.4, 5.6, 6.2 and 7.4 were open when archived. The previous observations and acceptance criteria remain in force.

## Main qualification on 2026-12-26

Candidate `4b266c6549dd1dda45b3db5651c7eaf7f57ebb66` contains the frozen product and synchronized specifications. All results below concern this SHA.

- [Push CI](https://github.com/nashabanov/moth/actions/runs/51879538358) and [full CI](https://github.com/nashabanov/moth/actions/runs/51879549316) passed with 83.29% workspace line coverage. Local format, locked build, Clippy, 240 baseline tests, four installed-engine tests, seven helper tests, five bottle tests, workflow checks, workspace boundaries, links and all 14 strict OpenSpec validations passed.
- [Helper and network acceptance](https://github.com/nashabanov/moth/actions/runs/51879555155) passed installation, single route and dual stack. Three route replacements captured positive controls and zero direct sends (15, 11 and 14 ready samples). SOCKS and HTTP link recovery restored inventory.
- [Initial package rig](https://github.com/nashabanov/moth/actions/runs/51879557820/attempts/1) could not confirm Cargo helper removal at ci_full_tunnel.py line 650. [Fresh repeat](https://github.com/nashabanov/moth/actions/runs/51889513829) passed Homebrew, archive and Cargo installation, proxy and tunnel after reinstall, interrupted service upgrade reconciliation and verified removal. No test or product changes between attempts. The earlier [branch trial](https://github.com/nashabanov/moth/actions/runs/51878524426) failed at setup after interrupted removal (line 617). Neither failure captured sufficient privileged state to identify the cause. The successful repeats do not establish a fix. The management implementation is unchanged since 0.1.0. [Branch CI](https://github.com/nashabanov/moth/actions/runs/51879087432) passed. [Branch bottle job](https://github.com/nashabanov/moth/actions/runs/51879071002) never acquired a runner.
- [Build](https://github.com/nashabanov/moth/actions/runs/51879552028) on macOS 26.7.3 arm64, Homebrew 7.0.21. Archive artifact 17885340992 passed local package and native menu checks. Extracted CLI recovery passed three SOCKS and three HTTP cycles with 11 daemon FDs throughout. CLI tarball SHA-256 `aa62f3f74975e8c9ea06c94632dbe428fd9fc5e82a60b5468830cbb05467dd18`. Internal menu ZIP SHA-256 `7b45d6353464317c7e7b143458c257460b6cbd795cd25bebe7fa50d1ed3b2b88`.
- Homebrew artifact 17885363309, review SHA-256 `75cd39bcb7e03c2fd349951d7dd09bf4c70aff2a7f791860508f31cf5964ddf9`. Recomputed OCI layouts, rejected an incorrect review hash and applied and reversed the two-formula patch in a copy. Both local pours passed on the builder with Rust present. CLI and menu binaries reused a single session in either launch order for both proxy modes. The helper hash matched. The menu signature verified after restoring the Homebrew prefix in a copy of Info.plist, as expected for a relocatable placeholder. Compared with run 51875939937, only the embedded formulas, install receipts and SPDX inventories differed. On the local Mac the staged Homebrew resolver selected arm64_tahoe for both formulas by default and declined both bottles for explicit source builds.
- Owner confirmed Projects was unused. Verified the description, five requested topics, empty homepage, Issues enabled, Wiki, Discussions and Projects disabled. Signed-out HTML showed Releases and no Projects tab after the change. Packages was configured in page data. Actual rendered package listing and visibility still need inspection. The homebrew-packages environment requires owner review and accepts only main.
- Earlier manual GUI, source and upgrade evidence applies to unchanged product code. Still unverified on this revision are installation on a clean Rust-free Mac, complete first-use and permission matrix, physical sleep/wake, Wi-Fi roaming, reboot, public GHCR delivery, default public tap installation and tag-dependent checks. The 0.1.0 physical-test exception was version-specific. No waiver is inferred.

### Main acceptance rerun, 2026-12-26

[Attempt 2](https://github.com/nashabanov/moth/actions/runs/51879557820/attempts/2) reran both the Linux controller and the Mac on the same `4b266c6` revision. The original Cargo uninstall failure did not recur there. During the Homebrew trial, uninstall returned an unverified outcome. The existing `ci_packages.sh` management check inspected the partial installation before one explicit retry. The [Mac log](https://github.com/nashabanov/moth/actions/runs/51879557820/job/160758553366) confirms proxy and tunnel operation after reinstall, interrupted upgrade reconciliation and verified removal for Homebrew, archive and Cargo. This is a recovery result. The intermittent first-attempt failure remains unexplained. No retries were added and no checks were removed.

All six workflow runs on the main revision concluded successfully, with 13 successful jobs and seven conditional skips. The earlier failed attempt remains part of the evidence. The open clean-host, physical, public distribution and RC-tag checks still block full release acceptance.

## Distribution, 2026-12-27

The owner authorized the reviewed artifacts, tap update, tag and release. [Protected promotion](https://github.com/nashabanov/moth/actions/runs/52035253705) used build 51879552028 and the exact review digest above. Both public package pages identify this repository, the client description and 0.1.1. Anonymous registry reads verified the index, platform manifest and complete layer for each package.

| Package | OCI index SHA-256 | arm64_tahoe bottle SHA-256 |
| --- | --- | --- |
| [moth](https://github.com/nashabanov/moth/pkgs/container/moth%2Fmoth) | `d89e72de40df0109430c709945b07b185561d8e3d00ca78067430ab6b94fafea` | `981e304cf7961a77902f2e5419c70fa13bc1f056c53bb212be6f058d4850b72e` |
| [moth-menu](https://github.com/nashabanov/moth/pkgs/container/moth%2Fmoth-menu) | `df370e61e9ebb7239f8e2f91cecc5974e1ea8c4515ff4af4cbf59545be0bbd06` | `1c523aa272ee9cf070fba59638bd86b8972137a03454eed71096fef3dd68c37a` |

On macOS 27.0.1 arm64, Homebrew with the standard prefix selected both formulas and downloaded both manifests and bottles into an empty cache. Both manifests named the reviewed revision. An isolated nonstandard prefix with no Rust tools on PATH poured the CLI by default, verified its receipt and passed brew test. Forcing the menu into that longer prefix failed relocation. The menu bottle targets /opt/homebrew. The host has Rust outside the test environment.

The first candidate staging regression test failed because a published bottle block remained in the disposable source tap. Removing that block only during staging restored the source test. All six packaging tests, 240 baseline tests, four installed-engine tests, seven helper checks, format, build, Clippy, workspace, links and strict OpenSpec checks passed. [Candidate packaging](https://github.com/nashabanov/moth/actions/runs/52035622810) passed. The [first installation trial](https://github.com/nashabanov/moth/actions/runs/52035622313/attempts/1) verified Homebrew source and archive forwarding but could not confirm archive helper removal. Attempt 2 did not acquire a Mac.

The release decision does not certify the Rust-free physical host, interactive denial, sleep, roaming or reboot scenarios. These remain unverified. No RC tag or physical trial is inferred from a branch run.

### Independent default installation on macOS 27.0.1 arm64

With owner approval, used /opt/homebrew and a temporary tap at d986550 with the reviewed recipes, an empty cache and a separate trust configuration. The existing system Xray symlink was preserved. The dry run required only the three absent Moth formulas. Ordinary installation selected both public arm64_tahoe bottles. The receipts, matching helper, CLI version, menu signature, Launch Services smoke test and formula tests passed. Both clients passed three SOCKS and three HTTP recovery cycles with 11 daemon FDs throughout and no Xray on the tested daemon PATH. Both default reinstalls used bottles. Removed the menu first and retested the CLI and shared engine. Removed the CLI, dependency and temporary tap. The final Cellar inventory matched the baseline. Homebrew installed its own test gems. Rust was absent from the install PATH but present elsewhere on the host. No privileged tunnel changes were made locally.

This independent check uses the two published packages without a Linux peer or a privileged helper. Hosted source and tunnel qualification remains separate. Attempts 2 and 3 of the candidate package workflow lacked runner capacity.
