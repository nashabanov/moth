# Workspace boundaries

Accepted.

Keep the package and binary named `moth` at the workspace root. Place workspace members under `crates/`, use one lockfile and include every member in root build and test defaults. The table lists permitted direct production dependencies within the workspace. Each member declares only the subset it uses.

| Package | Responsibility and public contract | Allowed members |
| --- | --- | --- |
| moth-core | Synchronous lifecycle model, asynchronous controller, resource ownership ledger, observation values and runner contract. | None |
| moth-user-paths | Effective-user identity and trusted parent-path validation shared by the catalog and endpoint. Return a neutral error mapped by each caller. | None |
| moth-transport | Verified Unix socket exchanges, bounded framing, wire errors and an owned listener with checked release. | core, user-paths |
| moth-xray | Xray configuration validation, bounded file import, engine preflight, launch, probing, sampling and reaping. Implement the core runner contract. | core |
| moth-profiles | Import and resolve pinned profiles, validate generated and stored Xray inputs, publish atomic catalog and subscription revisions. | core, xray, user-paths |
| moth-daemon | Admit and dispatch verified requests, serialize switches, assemble the production controller and drain accepted work on shutdown. | core, transport, xray |
| moth-tui | Render status, submit explicit client actions and restore the terminal. | core, transport, profiles |
| moth-tunnel-helper | Standalone privileged executable. Select the OS backend at build time and expose operations over local IPC. | None |
| moth | Parse commands and compose CLI, dashboard and daemon entry points. | Library members as needed |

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

CLI, IPC and catalog compatibility are tested across package boundaries. The root executable composes the client launcher. The daemon factory supplies the Xray runner to the core controller.
