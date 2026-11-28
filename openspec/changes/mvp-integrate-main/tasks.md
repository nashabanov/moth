# Tasks

## 1. Prepare root acceptance alongside the library agents

- [ ] 1.1 Record the reviewed common base and the six library change IDs from design.md. Run `cargo test --locked -p moth` and record baseline failures before combining any changes.
- [ ] 1.2 Map milestone 3 to root tests in `tests/profiles.rs` and `profile_bootstrap_and_switch_keep_generation_identity`. Verify independent clients import, refresh, resolve and switch a pinned profile. Cover stable identity on equivalent refresh and preservation of the active revision.
- [ ] 1.3 Map milestone 4 to `tests/foreground.rs`, `tests/daemon_cli.rs` and `dashboard_http_and_observation_workflow`. Check local HTTP readiness, explicit check exit codes, passive observation, traffic and terminal cleanup. Reuse passing assertions. For a root defect, run a focused failing test, fix the wiring and rerun it.

## 2. Accept and combine library handoffs

- [ ] 2.1 Collect the six reviewed revisions or evidence-only handoffs, their package test results and outstanding integration cases. Verify each diff against its assigned paths and confirm the public APIs still compose at the common base.
- [ ] 2.2 Combine the accepted work on the integration branch. Run `python3 scripts/check-workspace.py`, `cargo fmt --check`, `cargo build --locked` and `cargo test --locked` against the combined revision.
- [ ] 2.3 On a compatible macOS host with Xray 26.11.9, Python 3.11+, curl, OpenSSL, nettop, a PTY and loopback port 1080 available, run `cargo test --locked -- --ignored --test-threads=1`. Verify the controlled peer receives traffic, the dashboard restores the terminal, and owned resources are released. Record environment, revision and results.
- [ ] 2.4 Merge the verified integration revision into `main` through the repository's review workflow. Confirm the accepted revision is included using `git merge-base --is-ancestor <verified-revision> main`. If conflict resolution changes the tested tree, repeat integration checks on the resolved tree before acceptance.
