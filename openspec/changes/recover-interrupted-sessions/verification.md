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

[Packaged installation on an isolated Mac](https://github.com/nashabanov/moth/actions/runs/51697611081) passed with tap 112c5f1. Dispatch `gh workflow run macos-utun.yml --ref verify/recovery-packages -f packages=true`. The real CLI and menu installations selected c600039 on both cold install and reinstall after seeding the obsolete tag in each private Git cache. Homebrew, archive and Cargo exercised the proxy and dual-stack tunnel after reinstall, replaced the helper, recovered an interrupted upgrade and verified removal. The peer link and final network inventory were restored.

## Worker loss on the first rig

[Run 51699526617, attempt 2](https://github.com/nashabanov/moth/actions/runs/51699526617/attempts/2) used the c600039 source with an extra wait for Mac allocation. Setup recovered after the privileged drain command and a second runtime failed to disconnect the active tunnel. Killing only the worker stopped Xray. At 45 seconds the daemon still reported outstanding worker and helper resources. This attempt failed. The remaining duplicate installation job was cancelled.

A separate local Xray 26.11.9 process with a private Unix listener and a blackhole outbound left both the socket and an empty dns.lock after SIGKILL. The failing directory removal test reproduced the blocked cleanup. Recheck the fix and both tap pins before tagging.

The concurrent writer test also failed on two Linux runners and passed unchanged on retry. One hundred local repetitions passed. Holding the journal lock independently reproduced the same error after 252 ms and preserved existing records. The precise timing of the CI failures is unknown. A separate busy-journal test now exercises that path. Linux uses a memory-backed directory when available for the parallel success case. The production lock deadline is unchanged.
