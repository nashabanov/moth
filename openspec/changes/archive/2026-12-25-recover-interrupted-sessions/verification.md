# Recovery qualification

## Local checks on 2026-12-25

Tested source `c600039534bc46a8e089f990aa31c9ceda083f47` on macOS 27.0.1 (26A434), arm64, Rust 1.99.0 and Xray 26.11.9. The host retained its existing VPN. All network fixtures used isolated runtimes and loopback. Privileged trials belong to the separate Actions rig.

- `cargo fmt --check`, `cargo build --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `python3 scripts/check-workspace.py` and `openspec validate --all --strict` passed (15 OpenSpec items).
- `cargo test --locked` passed 229 tests with four installed-engine tests ignored. All four passed with `cargo test --locked --workspace -- --ignored`. The peer fixture reported 127 forwarding and listener-release cases. The seven Python rig tests passed with `python3 -B -m unittest discover -s crates/moth-tunnel-helper/tests/macos`.
- `cargo test --locked -p moth-daemon worker_loss` exercised a worker that died without descendants and one that passed a locked file to a sleeping subprocess before killing itself. The original controller confirmed shutdown with the lock still held. After recovery the lock could be taken immediately and the synthetic DNS socket directory was gone. Helper inactivity was simulated in this test.
- `cargo test --locked --test foreground proxy_worker_loss` killed the proxy worker during validation, service and termination. The original validation case left a helper and snapshot outstanding. Each fixed run released the file lock, removed the snapshot, permitted a fresh bind and served another session. The fixture stopped its daemon. `cargo test --locked --test foreground explicit_control_preserves` confirmed unknown state with untouched socket and lock after daemon loss, then successful explicit activation and teardown.
- `cargo test --locked -p moth-tunnel-helper recovery_tests` checked two independent clients against one service, a pending journal entry and admission after interrupted removal. The version-only client regression passed in moth-transport.
- [Linux CI](https://github.com/nashabanov/moth/actions/runs/51696836422) passed.

## Homebrew source selection

Run `bash tests/packaging/formula-cache.sh c600039` in the tap checkout. A temporary Homebrew prefix downloads from a private copy of the repository. With a tag-only formula, a cold download selected c600039 but an existing clone with an older tag selected 08cbd08. The revision-pinned CLI and menu formulas both selected c600039 with an empty cache and a shallow cache lacking that commit. The temporary prefix, clones and local fixture tags were removed.

`tests/packaging/menu-formula.sh` used an isolated Homebrew prefix with a copy of the checked-out product sources. Menu launch, CLI installation, menu upgrade, rollback and removal passed. This offline trial did not install the system helper.

[Packaged installation on an isolated Mac](https://github.com/nashabanov/moth/actions/runs/51697611081) passed with tap 112c5f1. To reproduce, create a temporary branch from `112c5f16d94be612d447932671134ba7c0367b1a` in the workflow repository and run `gh workflow run macos-utun.yml --ref BRANCH -f packages=true`. The real CLI and menu installations selected c600039 on both cold install and reinstall after seeding the obsolete tag in each private Git cache. Homebrew, archive and Cargo exercised the proxy and dual-stack tunnel after reinstall, replaced the helper, recovered an interrupted upgrade and verified removal. The peer link and final network inventory were restored.

## Worker loss on the first rig

[Run 51699526617, attempt 2](https://github.com/nashabanov/moth/actions/runs/51699526617/attempts/2) used the c600039 source with an extra wait for Mac allocation. Setup recovered after the privileged drain command and a second runtime failed to disconnect the active tunnel. Killing only the worker stopped Xray. At 45 seconds the daemon still reported outstanding worker and helper resources. This attempt failed. The remaining duplicate installation job was cancelled.

A separate local Xray 26.11.9 process with a private Unix listener and a blackhole outbound left both the socket and an empty dns.lock after SIGKILL. The failing directory removal test reproduced the blocked cleanup. Recheck the fix and both tap pins before tagging.

The concurrent writer test also failed on two Linux runners and passed unchanged on retry. One hundred local repetitions passed. Holding the journal lock independently reproduced the same error after 252 ms and preserved existing records. The precise timing of the CI failures is unknown. A separate busy-journal test now exercises that path. Linux uses a memory-backed directory when available for the parallel success case. The production lock deadline is unchanged.

## Corrected source

On the same host, `e9240673bcda36795672f0e02e859e12e4a4bd4d` passed the format, build, Clippy and strict OpenSpec commands above. All 231 baseline tests and four installed-engine tests passed. The new private DNS lock test preserved a symlink and a held lock, then removed the unlocked file. Killing the synthetic worker released the inherited lock and removed both DNS entries and their directory. [Source CI](https://github.com/nashabanov/moth/actions/runs/51702379102) and [tap CI](https://github.com/nashabanov/moth/actions/runs/51702453865) passed on the first attempt. Tap 29bcfb1 selected the corrected SHA in all four cases with `bash tests/packaging/formula-cache.sh e924067`.

[Dual-stack drill](https://github.com/nashabanov/moth/actions/runs/51702378180/job/159826632183) passed on an isolated Apple silicon Mac running macOS 26.7.3 (25G342) and Xray 26.11.9. To reproduce, create a temporary branch from `e9240673bcda36795672f0e02e859e12e4a4bd4d` in the workflow repository and run `gh workflow run macos-utun.yml --ref BRANCH -f dual_stack=true -f packages=false` at e924067. The Linux controller challenged the Mac during link loss and authorized restoration. The rig simulated interruption immediately after administrative quiesce. Same-build setup reopened admission and the enrolled CLI connected. A second runtime received refusal while the original tunnel delivered fresh TCP and UDP over both families. After SIGKILL of the worker alone, ps found neither worker nor Xray, daemon ownership cleared and history confirmed release. The subsequent idle check, inventory comparison and direct exchanges passed. The log recorded the refusal at 01:45:19.663 UTC, observed release at 01:45:19.962 and restored delivery at 01:45:20.050. These are runner timestamps, not a latency guarantee.

The same job passed daemon, helper, engine, link, gateway and carrier interruptions, three route replacements, and SOCKS and HTTP loss with pending requests. A guest TLS handshake timed out during the link interruption exercise. Both proxy recovery checks verified fresh delivery and inventory. The final helper uninstall and rig teardown passed. Two other jobs could not acquire hosted machines on the first attempt.

[Helper acceptance retry](https://github.com/nashabanov/moth/actions/runs/51702378180/attempts/2) passed single-route and installation checks on the same SHA, retaining the successful dual-stack results. [Package qualification](https://github.com/nashabanov/moth/actions/runs/51702453532) passed on macOS 26.7.3. To reproduce, create a temporary branch from `29bcfb1e3ba48a88d38b313702b09ccef25b76bf` in the workflow repository and run `gh workflow run macos-utun.yml --ref BRANCH -f packages=true` at 29bcfb1. For both formulas the four Git cache inspections matched e924067 after installation and reinstallation. Each of Homebrew, CLI archive and Cargo passed the proxy and tunnel trials, interrupted service upgrade recovery and removal.

## Release candidate 3

The annotated tag `v0.1.0-rc.3` resolves to e924067. The formulas in the subsequent tap commit 29bcfb1 point back to that exact source. The offline guides and binaries carry version 0.1.0. No stable tag is needed.

For a clean local checkout of the tag, run `scripts/package-macos.sh dist`, `sh tests/packaging/cli-release.sh dist 0.1.0`, `scripts/build-macos-menu.sh --dist dist` and `tests/packaging/menu-release.sh dist 0.1.0`. Both archives passed integrity and tamper tests. The extracted app started and stopped in its own catalog through the launcher built from tests/menu/Package.swift.

Run `python3 -B tests/fixtures/release_recovery.py PATH_TO_EXTRACTED_CLI` with the qualified Xray binary first on PATH (SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`). The ordinary Homebrew wrapper failed the fixture's exact image precondition because lsof identified libexec/xray instead of bin/xray. The pinned engine passed both SOCKS and HTTP, three drained switches each, daemon descriptors 11/11/11, late reply, peer stall and loss, engine and daemon loss, explicit recovery, socket removal and listener rebind.

[Tagged CI](https://github.com/nashabanov/moth/actions/runs/51705004492) passed on Linux and macOS with 82.91% line coverage. [Archive build](https://github.com/nashabanov/moth/actions/runs/51705004510/attempts/2) passed after retrying a runner allocation failure. The draft job was skipped. Both workflows reported e9240673bcda36795672f0e02e859e12e4a4bd4d.

Download with `gh run download 51705004510 -n macos-arm64 -D dist` into an empty directory. The downloaded files passed the same checks as the local builds above, including the private app launch and the full extracted CLI recovery drill with the pinned Xray. Both sets of three descriptor counts remained 11/11/11. Temporary installs and isolated profiles were removed.

| GitHub artifact | Verified SHA-256 |
| --- | --- |
| moth-0.1.0-macos-arm64.tar.gz | `354999216b2957ff662bbf0d92ab93e42cdc522c32bde98ed977227e5d43a402` |
| Moth-0.1.0-macos-arm64.zip | `51730b8ab4268f983d69a346b9fc8aeca939eecfdb260d521869383a740447e2` |

This qualifies the candidate. A stable tag, public release and notarized menu distribution were outside this trial.
