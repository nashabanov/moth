# Implementation verification

Tested on 2026-11-29 on macOS 27.0.1 (26A434), arm64, with Xray 26.11.9, rustc 1.99.0, Python 3.13.18, OpenSSL 4.1.0 and curl 8.7.1. All profiles, credentials, peer processes, runtime directories and trust roots used by the fixtures are temporary.

## Reproduction

Run from the workspace root with the pinned toolchain.

```sh
cargo fmt --check
cargo build --locked
cargo test --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/check-workspace.py
openspec validate --all --strict
cargo test --locked --test profiles named_terminal_verification_workflow -- --ignored --nocapture
cargo test --locked --test profiles local_xray_peers -- --ignored --nocapture
cargo test --locked --test foreground real_engine_contract -- --ignored
```

The installed-engine matrix needs port 1080 available. The combined command `cargo test --locked -- --include-ignored` runs routine and installed-engine cases. Shell aliases, global proxy settings and a live provider account are unnecessary.

## Independent observations

| Contract | Trigger and evidence |
| --- | --- |
| Editor publication | A real PTY launches a quoted external editor with flags. The fixture checks draft permissions (0600), parent permissions (0700), failed editor exit, invalid text, correction, rename, replacement and intentional removal. Store tests compare accepted bytes before and after a conflict. A missing or replaced source does not affect a pinned input. |
| Catalog migration | Fixtures seed the old TOML independently, including duplicate names, a managed member, a provider definition and a missing original working directory. An incompatible daemon fixture receives only the version greeting during named activation and ping. They compare original bytes, reject insecure files and stale drafts, explicitly omit a broken member, and open an intentionally empty new catalog without reimport. |
| Local readiness and switching | A second client reads the captured name, generation and actual listener endpoint. Navigation alone keeps the current generation. Confirmation of an edited revision replaces it. Controlled event sequences exercise concurrent callers, candidate preflight rejection, post-drain failure and down racing a late child. |
| Selected outbound | Two VLESS Xray servers each direct traffic to a different loopback HTTPS origin. The origins record method, path and Host. An explicit check of each profile delivers HEAD /generate_204 to its own origin. The fixture supplies a temporary CA to the daemon for the test certificates. The two saved profiles use the same configured inbound port. |
| Failures on a ready path | A redirect, a certificate invalid for the fixed hostname and a withheld response all fail the request. After stopping the second peer, curl still reaches its origin directly. A subsequent Moth check fails without delivering another request. |
| Isolation and cancellation | With a check through the second peer suspended after its origin received HEAD, curl sends a separate request through the primary listener to the first origin. The listener continues serving on the same generation. A second simultaneous ping returns busy. CLI interruption and Escape in the owning TUI cancel the check. A TUI disconnect drains a borrowed check. A deterministic runner exercises late spawn, failed release, retained ownership and retry. |
| TUI and CLI | PTY tests start with an empty list, invoke the editor, search, explicitly connect and switch, reopen a live session, inspect history and disconnect from another client. A separate synthetic preflight gate holds startup and switching while the TUI observes each pending state and disconnects. Terminal attributes are compared before and after. Ratatui tests cover ordinary, compact, tiny and restored sizes, distinct cursor and active markers, long names and removed entries. CLI tests pipe interactive entry points and inspect help, exit codes and sanitized output. |
| History and shutdown | A listener deliberately held by the fixture makes startup fail. Historical events remain available after daemon exit and profile removal. A synthetic engine writes oversized lines and a credential next to a recognized error. Only its static error classification is displayed. Other tests exercise journal retention, interleaved writers, incomplete records and unavailable storage. The installed-engine tests verify removal of the control socket and private engine inputs, listener release and exit of fixture-owned processes. |
| Share-link compatibility | 28 VLESS/Trojan transport, security and mode combinations were edited, preflighted, connected to matching local Xray peers and used to forward a request to an independent loopback HTTP origin. Each case verifies listener release. |

## Interpretation

The HTTPS evidence establishes routing through the chosen revision under the tested conditions. The fixture substitutes controlled servers for the public verification destination. It does not measure that destination's current availability. Hardware sleep, physical network transitions and privileged routing retain their separate acceptance status. [Platform acceptance](../../../specs/macos-platform-acceptance/spec.md)
