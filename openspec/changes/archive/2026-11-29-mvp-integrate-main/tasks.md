# Tasks

## 1. Prepare root acceptance alongside the library agents

- [x] 1.1 Record the reviewed common base and the six library change IDs from design.md. Run `cargo test --locked -p moth` and record baseline failures before combining any changes.
- [x] 1.2 Map milestone 3 to root tests in `tests/profiles.rs` and `profile_bootstrap_and_switch_keep_generation_identity`. Verify independent clients import, refresh, resolve and switch a pinned profile. Cover stable identity on equivalent refresh and preservation of the active revision.
- [x] 1.3 Map milestone 4 to `tests/foreground.rs`, `tests/daemon_cli.rs` and `dashboard_http_and_observation_workflow`. Check local HTTP readiness, explicit check exit codes, passive observation, traffic and terminal cleanup. Reuse passing assertions. For a root defect, run a focused failing test, fix the wiring and rerun it.

## 2. Accept and combine library handoffs

- [x] 2.1 Collect the six reviewed revisions or evidence-only handoffs, their package test results and outstanding integration cases. Verify each diff against its assigned paths and confirm the public APIs still compose at the common base.
- [x] 2.2 Combine the accepted work on the integration branch. Run `python3 scripts/check-workspace.py`, `cargo fmt --check`, `cargo build --locked` and `cargo test --locked` against the combined revision.
- [x] 2.3 On a compatible macOS host with Xray 26.11.9, Python 3.11+, curl, OpenSSL, nettop, a PTY and loopback port 1080 available, run `cargo test --locked -- --ignored --test-threads=1`. Verify the controlled peer receives traffic, the dashboard restores the terminal, and owned resources are released. Record environment, revision and results.
- [x] 2.4 Merge the verified integration revision into `main` through the repository's review workflow. Confirm the accepted revision is included using `git merge-base --is-ancestor <verified-revision> main`. If conflict resolution changes the tested tree, repeat integration checks on the resolved tree before acceptance.

## Integration evidence

The reviewed common base is `4c855c9d6cc61d137567f8712de6846cc567f95e`. The library changes are `mvp-core-contract`, `mvp-xray-contract`, `mvp-profiles-contract`, `mvp-transport-contract`, `mvp-daemon-contract` and `mvp-tui-contract`.

The baseline `cargo test --locked -p moth` on the common base first stopped at `daemon_cli`. The sandbox denied `UnixListener::bind` in `lost_mutation_reply_does_not_replay_the_request` and `refused_private_socket_preserves_identity_and_reports_unknown_proxy_state`. The same command outside the sandbox, with Python 3.13 on the PATH, passed 40 tests with 4 installed-engine tests ignored.

| Milestone | Root acceptance coverage |
| --- | --- |
| 3 | `tests/profiles.rs` imports and reopens a saved profile after removing its input file. `local_https_refresh` checks that equivalent plain and Base64 refreshes preserve catalog IDs and that invalid or stale responses preserve the last good revision. `profile_bootstrap_and_switch_keep_generation_identity` exercises independent clients, same-generation retry, rejected target preflight, successful replacement and active profile removal. The installed-engine `refresh_and_switch_workflow` checks that a refreshed member is pinned at activation and that removing it through another refresh leaves the active status intact. |
| 4 | `tests/foreground.rs` checks owned HTTP readiness, malformed replies, cancellation and a foreign listener. `tests/daemon_cli.rs` checks passive observation and check failures without daemon startup. The installed-engine `dashboard_http_and_observation_workflow` checks local readiness with an unreachable peer, explicit successful and failed checks, passive observation, traffic at a controlled origin, terminal restoration, socket and config removal, and listener release. |

The focused `cargo test --locked -p moth --test profiles dashboard_http_and_observation_workflow -- --ignored --exact --nocapture` passed on the common-base binary with added root fixture assertions. The dashboard showed an unavailable daemon without starting one. Explicit checks returned exit codes 0 and 1, and passive observation kept the controlled TLS origin untouched. Quit and SIGINT both restored the PTY attributes, and an independent CLI observed the same connected generation and profile after the interrupt.

The coordinator reviewed each library handoff. Each unstaged overlay was based on the reviewed common commit and limited to its crate and task checklist. The combined workspace compiled with the existing public APIs.

| Library change | Package result from the handoff |
| --- | --- |
| `mvp-core-contract` | `cargo test --locked -p moth-core` passed 13 tests. |
| `mvp-xray-contract` | `cargo test --locked -p moth-xray` passed 12 tests. |
| `mvp-profiles-contract` | `cargo test --locked -p moth-profiles` passed 7 tests. |
| `mvp-transport-contract` | `cargo test --locked -p moth-transport` passed 20 tests. |
| `mvp-daemon-contract` | `cargo test --locked -p moth-daemon` passed 7 tests. |
| `mvp-tui-contract` | `cargo test --locked -p moth-tui` passed 7 tests. |

In the `mvp-integrate-main` worktree, `python3 scripts/check-workspace.py`, `cargo fmt --check`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo build --locked` passed. The combined `cargo test --locked` passed 106 tests with 4 installed-engine tests ignored.

### Installed-engine acceptance

The combined unstaged tree on `mvp-integrate-main` was tested on macOS 27.0.1 (26A434), arm64, with stable Rust 1.99.0, Xray 26.11.9, Python 3.13.18, curl 8.7.1, OpenSSL 4.1.0, macOS nettop, an allocated PTY and initially free loopback port 1080. The test commands ran outside the sandbox so pathname sockets, loopback services and process inspection worked. Cargo used a dedicated build target directory. The fixtures used private temporary paths and controlled origins. No preexisting Moth, proxy or certificate environment overrides were present.

In the first serial installed run, three tests passed and `local_xray_peers` failed with `ModuleNotFoundError: tomllib`. Running the same command through the stable Cargo executable directly preserved the Python 3.13 path into the test process. The complete `cargo test --locked -- --ignored --test-threads=1` rerun passed all four tests.

| Passing test | Observed outcome |
| --- | --- |
| `real_engine_contract` | Trojan and VLESS became locally ready. Shutdown removed the temporary configs and released the proxy listeners. |
| `dashboard_http_and_observation_workflow` | A controlled origin received proxied traffic. The owned Xray socket counters increased by at least 131,072 bytes in both directions. Explicit checks exercised SOCKS5 and HTTP, TLS rejection, redirects, timeout and pending-check observation. Passive observation sent no origin request. The dashboard restored the PTY after quit and SIGINT, the daemon kept the connected generation, and a pending check survived a dashboard quit. The fixture verified control socket, config and listener release. |
| `local_xray_peers` | Raw TLS, REALITY, Vision and XHTTP packet-up each returned the controlled origin's expected response through SOCKS5 and released the client and peer listeners. |
| `refresh_and_switch_workflow` | Independent clients refreshed the subscription, switched to a pinned member, removed that member by refreshing again and observed the same active status. The daemon released its control socket after shutdown. |

After the routine suite and both installed runs, OS inspection found no Moth, Xray, nettop or Python fixture process, control socket, or listener on port 1080. The isolated fixture directories were empty and removed. The staged integration tree matched the reviewed tree `ed094d94821cd4dd6ae2c9786bfd674c782c9fbe` before archival. Local acceptance uses one implementation commit and a fast-forward of `main` from the reviewed common base.
