# Design

## Context

ADR 0003 assigns session authority to a daemon reached through a Unix socket. Today the CLI starts that daemon by executing the same binary with the private argument `__daemon`. Cargo package boundaries can change independently of that process boundary.

## Goals / Non-Goals

Each independently testable subsystem has an owner, a typed entry point and a bounded dependency set. The scope is local Rust composition. New executables, network protocols, platform support and catalog migrations are outside this change.

## Decisions

### Workspace members

Keep the package and binary named `moth` at the workspace root. Place library members under `crates/`, use one lockfile and include every member in root build and test defaults. The table lists permitted direct production dependencies within the workspace. Each member declares only the subset it uses.

| Package | Responsibility and public contract | Allowed members |
| --- | --- | --- |
| moth-core | Synchronous lifecycle model, asynchronous controller, resource ownership ledger, observation values and runner contract. | None |
| moth-user-paths | Effective-user identity and trusted parent-path validation shared by the catalog and endpoint. Return a neutral error mapped by each caller. | None |
| moth-transport | Verified Unix socket exchanges, bounded framing, wire errors and an owned listener with checked release. | core, user-paths |
| moth-xray | Xray configuration validation, bounded file import, engine preflight, launch, probing, sampling and reaping. Implement the core runner contract. | core |
| moth-profiles | Import and resolve pinned profiles, validate generated and stored Xray inputs, publish atomic catalog and subscription revisions. | core, xray, user-paths |
| moth-daemon | Admit and dispatch verified requests, serialize switches, assemble the production controller and drain accepted work on shutdown. | core, transport, xray |
| moth-tui | Render status, submit explicit client actions and restore the terminal. | core, transport, profiles |
| moth | Parse commands and compose CLI, dashboard and daemon entry points. | All members as needed |

Dependency names in the final column omit the moth prefix. Keep the Xray schema in the adapter and expose the validation entry point used for profile import and daemon preflight. Core owns the existing maximum size of an opaque session input. File loading, catalog reads and wire decoding enforce that limit before accepting input. Transport owns its separate frame header limit.

Keep private path validation in a leaf crate because catalog and socket discovery both canonicalize the parent and check ancestor ownership and permissions. Keep catalog file checks, socket peer checks and Darwin runtime-directory discovery with their respective consumers. The leaf has no IPC or catalog dependencies.

### Core invariants

| Allowed responsibility | Boundary |
| --- | --- |
| Lifecycle and resource ownership | The synchronous model consumes explicit events, including time observations. Deterministic event sequences verify its transitions without an executor. |
| Tokio coordination | The controller may use tasks, channels, timers and cancellation to coordinate a generation. Inject elapsed time or drive Tokio time explicitly in deadline tests. |
| Serde and domain values | Domain types may derive Serde. Transport owns versioned wire representations, serialization, framing and compatibility tests. |
| Runner contract | Define only operations required by the existing controller. Carry opaque input, generation-scoped events, cancellation, resource acquisition and release outcomes. Keep protocol support and engine selection outside the interface. |

Core excludes Reqwest, Xray JSON schemas, IPC codecs, filesystem operations, Unix/macOS APIs and CLI/TUI code. Represent paths as data where existing input needs them. Keep raw OS handles in the adapter and logical resource ownership in core. CI checks actual production package edges and core's HTTP/UI dependencies. Source and public API review cover responsibilities that Cargo metadata cannot detect, including filesystem calls via the standard library.

### Contracts at the seams

- **Observations.** Move deterministic observation values into core. Replace the concrete HTTP client in controller messages with the generation-bound check operation the controller invokes. Keep Reqwest, proxy selection and network timing in Xray. Origin parsing returns a domain validation error that transport maps to its existing wire error. Verify that cancelling a check prevents its late result from updating a replacement generation.
- **Runner and controller.** Core accepts an injected runner. The production factory in moth-daemon wires the Xray implementation into that controller. A deterministic runner exercises the same interface in tests. Use only the existing lifecycle, observation and resource operations. A generic multi-engine framework, plugin system, engine registry and speculative extension points are outside scope. The daemon owns accepted operations through drain. The runner retains acquired handles through confirmed release and reports outstanding ownership after partial cleanup. A later down retries outstanding releases.
- **Transport and daemon.** Transport authenticates peers and decodes one complete request before handing it to admission. Admission owns accepted work even if writing the reply fails. Transport owns frame deadlines and the existing bounded client connection/bootstrap policy. The application supplies the daemon launcher at the client boundary, including for dashboard calls. Mutations with an unknown outcome retain the existing retry semantics. The daemon holds the bound endpoint until drain completes.
- **Profiles and clients.** Resolving a profile returns its pinned ID, revision and validated input. Clients can submit this value over IPC. The daemon can operate on it without opening a catalog. Public status, display errors and logs omit raw inputs, subscription data and engine output.
- **Construction and compatibility.** Replace Controller::foreground() with a free production factory in moth-daemon. Rust requires inherent methods to live with their type, and the controller belongs to moth-core. Migrate internal Rust callers and test imports directly. The unpublished root package ships the existing moth executable. CLI behavior, exit codes, IPC bytes and disk data form the compatibility boundary.

## Risks / Trade-offs

- Acyclic Cargo manifests can still admit an unwanted dependency. Check the table against Cargo metadata in CI, including optional and target-specific production edges. Check the core dependency tree for forbidden HTTP and UI dependencies. Keep internal modules private and exercise public APIs with consumer tests.
- Moving both wire peers together can mask a protocol regression. Exercise both directions against fixed current-version frames, including binary input, legacy status, optional observations, malformed frames and size limits. Retain existing catalog fixtures and CLI exit/output checks.
- Moving test targets can break manifest-relative fixture paths or hide member tests. Keep binary integration tests and their fixtures at the root and confirm the workspace-wide test inventory includes each migrated suite.

## Migration Plan

After review, update contributor guidance and extract leaves first. Move codec and endpoint code before daemon dispatch. Extract controller and runner contract together, then wire the Xray implementation through the production factory. Move UI last and keep the executable usable at each step. Run member contracts and the existing workspace suite after each slice. Each slice can be reverted independently in reverse order because the migration preserves wire and disk formats.
