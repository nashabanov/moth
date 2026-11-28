# Tasks

## 1. Establish workspace and core boundaries

- [x] 1.1 After design review, replace the single-package instruction in AGENTS.md and document the dependency table in an ADR. Capture the baseline with `cargo test --locked -- --list`, including ignored tests.
- [x] 1.2 Create the workspace. Extract the synchronous model, domain values and resource ledger into moth-core. Exercise the existing deterministic lifecycle suite directly. Allow Serde for domain types and Tokio for controller coordination. Review core for filesystem operations, Unix/macOS APIs, Xray schema, IPC serialization and framing, Reqwest and CLI/TUI code.
- [x] 1.3 Extract the shared UID and trusted-parent checks into moth-user-paths. Verify both catalog and socket callers reject unsafe paths and retain their existing sanitized errors.

## 2. Separate the adapters

- [x] 2.1 Place Xray configuration validation in moth-xray and extract moth-profiles. Verify the shared opaque input size limit at file, catalog and wire boundaries. Run catalog compatibility, pinned revision, VLESS and atomic refresh regression tests.
- [x] 2.2 Capture fixed wire fixtures from the current codec. Extract moth-transport with typed exchanges and a launcher callback. Verify old/new frames in both directions, including malformed input, deadlines, peer checks and concurrent bootstrap.
- [x] 2.3 Define the smallest runner contract required by the existing controller in moth-core and move async controller coordination there. Cover generation-scoped events, cancellation during acquisition, confirmed release and retries after partial cleanup. Keep engine protocol support private to the adapter. Exclude a generic multi-engine framework, plugins, an engine registry and speculative extension points. Exercise cancellation with a deterministic runner and child reaping with the existing Xray fixture.
- [x] 2.4 Replace reqwest::Client in controller messages with a generation-bound check operation. Return a domain error from origin validation and map it in transport. Verify stale observations are discarded and invalid origins retain their existing wire error.

## 3. Compose hosts and enforce dependencies

- [x] 3.1 Extract moth-daemon and replace Controller::foreground() with a production factory that injects the Xray runner. Migrate internal callers. Verify switch/down races, client disconnect and orderly termination.
- [x] 3.2 Move the dashboard into moth-tui and compose all entry points from the root moth package. Update test imports and fixture paths. Verify terminal restoration, CLI commands and exit codes using the existing executable tests.
- [x] 3.3 Check the allowed workspace production edges from Cargo metadata in CI, including optional and target-specific edges. Verify the check rejects a prohibited acyclic edge and Cargo rejects a production dependency cycle. Review new production dependencies and public exports against actual consumers.

## 4. Verify the workspace as shipped

- [x] 4.1 Retain root acceptance with `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`. Run the following workspace commands in CI. Run the final command in the existing macOS job after installing pinned Xray. Verify that the installed-engine tests execute there.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
cargo test --workspace --locked -- --list
cargo test --workspace --locked -- --ignored
```

- [x] 4.2 Compare the workspace test inventory with the original, mapping renamed or relocated tests to their equivalent coverage. Record evidence for each acceptance criterion below.

## Definition of Done

- [x] User-visible behavior matches the existing capability specifications.
- [x] CLI commands and exit codes match the baseline.
- [x] IPC wire format is backward compatible in both client/server directions.
- [x] The existing catalog opens without migration.
- [x] The workspace ships one user executable, moth.
- [x] Core is independent of infrastructure crates and satisfies the core invariants in design.md.
- [x] Each new production dependency has a documented current use.
- [x] Each newly public item is required by an identified consumer.
- [x] All existing tests are retained or mapped to equivalent coverage.
- [x] CI rejects cyclic and disallowed production dependencies.
- [x] The full workspace passes Clippy and tests, including contracts exercised against real Xray.

## Verification record

- The original inventory contained 68 tests. The workspace lists 72. The original sample test's parsing assertions live in moth-xray and its continuity assertions in moth-core. Remaining new cases cover fixed wire frames, invalid-origin error translation and rejection of unsafe ancestor directories through both CLI consumers.
- The macOS baseline passed 68 tests. The separate installed-engine run passed all four additional contracts with Xray 26.11.9, including verified loopback traffic over TLS, REALITY, Vision and XHTTP. CLI exit codes, daemon bootstrap, cancellation, dashboard behavior and shutdown are exercised through the shipped executable.
- A catalog written with the original executable reopened with its saved profile ID and name. File import and catalog reads accepted exactly 1 MiB and rejected one additional byte. The wire suite checked oversized payloads and byte-exact legacy request and error frames.
- Cargo metadata reports eight workspace members and one binary target. No external package or version was added to Cargo.lock. The core suite passed independently and every library compiled with its own dependencies and test targets. The production tree and source review located transport, filesystem, HTTP and terminal effects in their owning crates.
- The workspace policy check rejected an optional, Windows-specific core dependency on moth-user-paths in a temporary workspace. Cargo rejected a core-to-daemon cycle. Rustfmt, workspace Clippy with warnings denied, locked builds and the root and workspace test commands passed locally.
