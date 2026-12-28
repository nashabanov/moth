# Development

Start with the [repository checks](../CONTRIBUTING.md#make-a-change). The routine tests use synthetic configurations, loopback services and a pseudo-terminal.

## CI triggers

Every push and pull request runs `check` on Ubuntu. It validates workspace boundaries, checks formatting and runs the Python receipt tests and Rust unit tests for libraries and binaries. The [Linux command](../.github/workflows/ci.yml) skips one readiness test that uses the macOS path to `lsof`. The full macOS suite includes it.

For a candidate, finalize the release files on main and run
`gh workflow run release-macos.yml --ref main -f mode=build`. This runs
the Ubuntu checks, a Linux controller and one disposable Apple silicon Mac.
The Mac runs Clippy, workspace tests under coverage, engine tests, packaging,
local pours, route and helper trials, then the dual-stack and package trials.
Each stage must release its resources before the next stage. Retry the full
workflow after a controller or Mac failure so both use the same attempt ID.

A stable tag uses Linux to select a successful main build of the exact commit
and verify the CLI checksum before drafting a release. Missing or expired
artifacts require a fresh candidate run. Tags do not rebuild or publish packages.
An ordinary branch push runs only the portable checks.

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

The **macOS helper acceptance** workflow runs the nine real-utun interruption and cleanup cases on a disposable macOS runner. The installation step also exercises package upgrades, authenticated service access, the pinned engine and interrupted tunnel sessions. Run these privileged checks manually with `gh workflow run macos-utun.yml --ref BRANCH`. Check the **Verify host route, echo and cleanup** step for process, route and labelled UDP delivery results. The workflow installs checksum-pinned Xray and uses the runner's administrator access.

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

See [menu testing](menu-testing.md) for the internal ZIP and Homebrew fixture. For a local CLI archive use a fresh output directory and run `scripts/package-macos.sh dist` followed by `sh tests/packaging/cli-release.sh dist 0.1.1`. The tag workflow attaches only the CLI tarball and checksum to a draft.

## Proxy crash trial

On a disposable local runtime with the installed-engine prerequisites, run `python3 -B tests/fixtures/release_recovery.py target/debug/moth` after building, or supply the unpacked CLI path. The fixture interrupts its own peer and kills its own daemon. It checks independent delivery, process exit, listener reuse and snapshot cleanup for SOCKS5 and HTTP. It does not exercise the system tunnel.

## Homebrew bottle review

Use the existing [macOS release workflow](../.github/workflows/release-macos.yml).
A manual **build** rehearses the archives and two arm64 Tahoe bottles without a tag,
draft or registry write. Use a reviewed, pushed source commit.
The [shared tap](https://github.com/nashabanov/homebrew-tap) owns the three
recipes. Leave this repository's `Formula/` frozen at 0.1.1 for legacy installs
until public installation and migration checks pass. The builder stages the
candidate SHA in a private checkout of the shared tap. It records both Git
revisions, the generated recipes and their digests for review.

The qualification pin lives in [macos-xray.json](../scripts/macos-xray.json).
Changing the engine requires explicit compatibility testing and review of
that pin and the tap's `moth-xray` URL and checksum together. The builder
rejects mismatches. The updater never follows Xray releases.
Local formula tests use a sibling `../homebrew-tap` checkout by default.
Set `MOTH_TAP` to an absolute path for another checkout.

1. Run `python3 -B tests/packaging/bottles.py` and
   `ruby tests/packaging/check-release-workflow.rb`. Check the portable and native jobs, including
   the isolated package step. Inspect `homebrew-arm64` from the successful
   workflow run. Record run and artifact IDs, Homebrew version, OS, source SHA,
   bottle JSON and SHA-256 of `review.json`. Check the generated `tap.patch`
   changes only the two client recipes, including their common revision,
   version, GHCR root and hashes. Apply it on a disposable checkout at
   `tap-revision`. Compare the result against all three files in `Formula/`
   inside the artifact. Approving the digest authorizes these exact recipes.
2. Reproduce the review digest with
   `python3 scripts/bottles.py DIR SHA VERSION RUN_ID APPROVED_SHA256` in a
   fresh artifact directory. The script constructs Homebrew OCI layouts locally
   and verifies the receipts. No application container is built. Compare an
   independent rebuild, including files, architecture, signatures, dependencies
   and embedded helper hash. Explain any byte differences before approval.
3. On a disposable Apple silicon Mac with Homebrew, command line tools and no
   Rust installation, record the initial package inventory. Ensure no Moth kegs,
   Xray on PATH, cached client bottles or registry credentials. Stage the reviewed
   tap in a disposable prefix matching the builder. Install the two verified
   local bottle files, then run `bash tests/packaging/check-pour.sh 0.1.1 --clean`
   from this checkout with Python 3, jq and OpenSSL available. Confirm that
   neither Rust nor Cargo was installed. Exercise first launch through Launch
   Services, isolated profiles, reinstall, upgrade from 0.1.0 and removal in
   both orders. Inspect the remaining client after each removal. In a separate
   environment test explicit source builds and an unmatched bottle target.
   The hosted builder already has Rust and cannot establish this clean-host result.
4. **Package approval is separate from build, tag and release approval.**
   Before promotion the owner must restrict the GitHub environment
   `homebrew-packages` to main and configure required review. Do not dispatch
   without those protections. Only the owner may select **promote** on main
   with the exact successful build run ID and approved review digest at the
   same SHA. This job alone needs packages write, actions read and contents
   read. With the short-lived workflow token it checks all target tags for
   absence, uploads both bottles and verifies their registry digests. Only then
   does it publish `moth:homebrew-VERSION` under the same GHCR root. This OCI
   index reuses the CLI layers and carries the exact approved review and digest.
   No personal token or tap write is required.
5. Check both package pages under `ghcr.io/nashabanov/moth` for repository
   linkage, description, license, version and source revision. Get explicit
   approval before changing visibility. Verify anonymous pulls and default
   Homebrew selection from the proposed tap in a fresh environment. Repeat
   the clean-host checks. Keep the stable release in draft until these checks,
   CI, draft byte comparison, CLI-only downloads and release review all pass.
6. Once the stable release and approval index are both public, run
   `python3 -B scripts/update.py --package moth --dry-run` in the shared tap.
   The scheduled workflow checks the tag against the approved commit,
   verifies downloads and recipe digests, and tests both clients before
   committing them together. Recheck the public tap before announcing it.
   Version 0.1.1 alone uses the original archived review and source pin.

If either upload or check fails, stop and retain the prior tap. Record any
partial upload. Never overwrite a version. After rollout, revert the bottle
blocks to restore source installation, or revert both recipes together if the
source is faulty. Existing installations require explicit replacement with a
verified pair following the [rollback instructions](installation.md#upgrade-or-reinstall).
Retain published digests. For an incomplete promotion, use new bottle rebuild
numbers and repeat review before retrying. Once the approval index exists,
use a new release version. The updater refuses same-version replacements.
