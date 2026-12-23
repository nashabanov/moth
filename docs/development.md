# Development

Start with the [repository checks](../CONTRIBUTING.md#make-a-change). The routine tests use synthetic configurations, loopback services and a pseudo-terminal.

## CI triggers

Every push and pull request runs `check` on Ubuntu. It validates workspace boundaries, checks formatting and runs the Python receipt tests and Rust unit tests for libraries and binaries. The [Linux command](../.github/workflows/ci.yml) skips one readiness test that uses the macOS path to `lsof`. The full macOS suite includes it.

For a release candidate or a platform change, run `gh workflow run ci.yml --ref BRANCH`. After `check` passes, the `macos` job runs Clippy, the full locked build and test suite, helper receipt tests, installed-engine tests and coverage. Pushing a `v*` tag also runs both jobs. Before tagging, verify that both jobs succeeded on the candidate SHA. A green branch push can have a skipped `macos` job.

## Installed engine and coverage

On macOS, run `cargo test --locked -- --ignored` with Xray, OpenSSL, Node.js, Python 3.11+, curl and local port 1080 available. The installed-engine tests exercise the share-link matrix and named terminal workflows, including HTTPS delivery through two independent peers, cancellation, retained logs and listener cleanup.

The macOS job combines both test runs and requires at least 80% line coverage across the Rust workspace. Download `lcov.info` from the `rust-coverage` artifact or view the report on Codecov. To reproduce it locally with the same prerequisites, run

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version 0.9.4 --locked
cargo llvm-cov clean --workspace
cargo llvm-cov --workspace --locked --no-report
cargo llvm-cov --workspace --locked --no-report -- --ignored
cargo llvm-cov report --workspace --lcov --output-path target/lcov.info
cargo llvm-cov report --workspace --fail-under-lines 80
```

## macOS tunnel helper tests

Run the helper contracts from the repository root on macOS:

```sh
cargo test --locked -p moth-tunnel-helper
python3 -B -m unittest discover -s crates/moth-tunnel-helper/tests/macos
```

Ubuntu runs the Python contracts and macOS runs the Rust helper tests. They cover authenticated descriptor handoff, child descriptor isolation, journal recovery and UDP receipt validation.

The **macOS helper acceptance** workflow runs the nine real-utun interruption and cleanup cases on a disposable macOS runner. The installation job also exercises package upgrades, authenticated service access, the pinned engine and interrupted tunnel sessions. Run these privileged checks manually with `gh workflow run macos-utun.yml --ref BRANCH`. Check the **Verify host route, echo and cleanup** step for process, route and labelled UDP delivery results. The workflow installs checksum-pinned Xray and uses the runner's administrator access.

For the controlled dual-stack peer, console restoration drill and operation-by-operation privilege measurements, see the [macOS rig qualification procedure](../crates/moth-tunnel-helper/tests/macos/RIG.md).

## Platform evidence

Record the OS build, architecture, Moth revision, engine identity and fixture.
Name the failure trigger and correlate client observations with independent
peer receipts or system state. Compare resources against the initial inventory
after cleanup. Preserve the commands and measured results with the study.

Follow the [platform acceptance criteria](../openspec/specs/macos-platform-acceptance/spec.md)
for deferred trials. The [platform studies](research.md) and [menu acceptance report](../openspec/changes/archive/2026-12-12-implement-macos-menu-bar/acceptance.md)
describe the builds and fixtures used for earlier measurements.

## Package builds

Build the CLI and its tunnel helper together with `scripts/build-macos-tunnel.sh`. This builds the release helper first and embeds its SHA-256 in the CLI. Keep both executables in the same directory. Use `scripts/build-macos-tunnel.sh debug` for the debug profile.

See [menu testing](menu-testing.md) for the internal ZIP and Homebrew fixture. For a local CLI archive use a fresh output directory and run `scripts/package-macos.sh dist` followed by `sh tests/packaging/cli-release.sh dist 0.1.0`. The tag workflow attaches only the CLI tarball and checksum to a draft.

## Proxy crash trial

On a disposable local runtime with the installed-engine prerequisites, run `python3 -B tests/fixtures/release_recovery.py target/debug/moth` after building, or supply the unpacked CLI path. The fixture interrupts its own peer and kills its own daemon. It checks independent delivery, process exit, listener reuse and snapshot cleanup for SOCKS5 and HTTP. It does not exercise the system tunnel.
