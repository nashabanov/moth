# 0.1.1 local verification — 2026-12-26

Working tree based on 8bac5d9. Apple silicon, macOS 27.0.1 (26A434), Homebrew 7.0.20. No tag or published 0.1.1 assets. These trials cover local proxy and packaging behavior only. See [remaining evidence](tasks.md) before any release decision.

## Engine discovery and recovery

The 0.1.0 tap formula, built from e924067 in a disposable prefix with the verified keg-only engine, reported missing Xray when connecting a synthetic profile from a process with only the four system bin directories on PATH. The adapter regression initially returned MissingBinary despite a valid opt link. The corrected resolver passed the same test. CLI and log checks failed against the earlier guidance and passed after the messages changed.

Use the upstream arm64 ZIP from Formula/moth-xray.rb. Archive SHA-256 `233f0c66681cd0726f81a6b2b6ed6a5710869e312047b522e46ed53035bebd26`, extracted Xray 26.11.9 SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`.

```sh
MOTH_TEST_XRAY_ZIP="$archive" tests/packaging/menu-formula.sh
bash tests/packaging/formula-cache.sh e9240673bcda36795672f0e02e859e12e4a4bd4d
```

The first command substitutes the working checkout and workspace version in a temporary Homebrew tree. The menu launched via Launch Services with a separate catalog. Both the CLI and embedded client, then a reinstalled CLI, connected without putting the engine on the daemon PATH. Adding a rejecting PATH candidate before a switch preserved the original generation and a fresh HTTPS receipt. Removing it allowed an explicit switch. In each SOCKS5 and HTTP trial, three drain cycles yielded 11/11/11 daemon descriptors. The fixture verified independent origin receipts, peer stall and loss, engine and daemon loss, explicit recovery, process exit, socket and snapshot cleanup and listener reuse. The fixture removed its private kegs and checked the shared dependency lifetime. The separate Git cache control resolved **the existing public pin** on cold and stale caches for both clients. Repeat with the committed candidate.

## Local packages and checks

Run the [development checks](../../../docs/development.md) with the verified binary directory first on the fixture PATH. The baseline and four installed-engine tests passed together with 83.58% workspace line coverage using cargo-llvm-cov 0.9.4. The first coverage trials exposed a held test port and a transient WouldBlock after dropping a fixture lock. Explicitly releasing these test resources resolved both in the repeat. Production DNS cleanup is unchanged.

Local distribution hashes below identify these builds only. Recompute after any rebuild.

| Asset | SHA-256 |
| --- | --- |
| moth-0.1.1-macos-arm64.tar.gz | `1fb58023b1a879e35b9a6402cb3e2d0a31a30146ed0e515d64ab0561759cfd1b` |
| Moth-0.1.1-macos-arm64.zip | `fa636c37aca97a21c4dfbf6413a8bd0b046202d1db7aa4d942edc81b1f1c97fe` |

Both package checks rejected altered copies. The CLI archive passed architecture, embedded helper, version and offline link checks. The packaged menu passed signature checks and `scripts/test-macos-menu.sh` with its local peers. The extracted CLI and a separate Cargo install from `scripts/install-macos-source.sh` passed `python3 -B tests/fixtures/release_recovery.py PATH_TO_CLI` with the same drain counts. Cargo removal eliminated both test executables.

Preview images came from a live Ghostty window and the AppKit companion's actual menu opened by an isolated test launcher with the same running daemon. Only synthetic profiles and loopback peers were used. The screenshots exclude the desktop. Metadata was stripped and the session was disconnected. The small mark comes from the existing connected icon.

## Outstanding release gates

The signed-out repository showed Releases and no About description, URL or topics. Packages was absent from the returned sidebar. The API showed Issues and Projects enabled, Wiki and Discussions disabled. Leave settings to the [owner checklist](design.md#manual-github-settings-checklist--owner-approval-only).

The registry tests use synthetic bottle data and a local stand-in for skopeo. Native arm64 Tahoe bottles, matching default pours on a clean Mac without Rust, hosted CI, package promotion and public downloads remain unverified. Local Rust is installed and the host runs macOS 27. No privileged helper setup, physical transition, dual-stack rig or public package test is implied by these results. All rows of the [manual checklist](tasks.md#manual-regression-checklist) remain unverified on this candidate. **NO-GO for publication.**
