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

Run the [development checks](../../../docs/development.md) with the verified binary directory first on the fixture PATH. The baseline and four installed-engine tests passed together with 83.58% workspace line coverage using cargo-llvm-cov 0.9.4. The first coverage trials exposed a held test port and a transient WouldBlock after dropping a fixture lock. Explicitly releasing these test resources resolved both in the repeat. Production DNS cleanup is unchanged.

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

Downloaded homebrew-arm64 from run 51869801783. Regenerated both layouts per the [review procedure](../../../docs/development.md#homebrew-bottle-review). The SHA-256 of review.json was `22a99085bf5b71a15ef52c13000607687a200cfd9ef64ee8d23facd19ab0b993`. Verified index, manifest, config and layer digests and sizes, exact layer bytes, descriptions, source link, revision and versions. An incorrect review digest failed. Applying and reversing tap.patch in a disposable copy returned a byte-identical Formula directory. The working tap pins remain at 0.1.0.

On the local Mac, unpacked both bottles into an isolated directory and used the release_recovery.py synthetic peers with the verified engine on PATH. Started a private daemon with the CLI, connected office, then used the menu's embedded client to request office again, compare the generation and ping. Switched to home and verified fresh receipts through both clients. Repeated in reverse order for both SOCKS5 and HTTP. All four trials drained the listener, child processes and daemon socket. This covers the two command binaries, not Launch Services permissions.

## Outstanding release gates

The signed-out repository showed Releases and no About description, URL or topics. Packages was absent from the returned sidebar. The API showed Issues and Projects enabled, Wiki and Discussions disabled. Leave settings to the [owner checklist](design.md#manual-github-settings-checklist--owner-approval-only).

Registry failures and partial writes were simulated offline. No registry writes, anonymous pulls or package page checks were performed. Clean installation without Rust, default selection, bottle upgrade and removal in both orders, unmatched-target fallback, interactive permission prompts and GUI cold starts across different PATH values still need independent evidence. The hosted link-loss results cover only the stated triggers. Physical sleep, roaming, reboot and the full manual transition matrix remain unverified. **NO-GO for publication.**
