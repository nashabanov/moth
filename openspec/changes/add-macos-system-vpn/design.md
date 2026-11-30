# CLI tunnel design

## Context

[Darwin TUN research](../../../docs/research.md) found that Xray 26.11.9 accepts a TUN configuration and has a Darwin path for an inherited tunnel descriptor. In that path the caller configures the interface and routes. The configuration check did not open an interface. Apple recommends Network Extension for production VPNs. Each raw-TUN combination therefore needs independent runtime evidence.

## Goals and scope

Provide a terminal-only full tunnel for an explicitly selected, pinned Moth profile. Keep ordinary proxy commands usable without elevated privileges or helper installation. A native VPN entry, a graphical host and persistent blocking after disconnect are outside this change.

## Decisions

### Installation and updates

All three distribution channels supply compatible CLI and helper builds. Package installation runs as the user. Explicit setup requests administrator approval, installs a root-owned helper and launchd definition in protected system locations, and records the enrolling user. The service must never execute a binary from a user-writable Homebrew prefix, Cargo bin directory or extracted archive. Repeated setup reconciles the same installation. Stage and verify replacements before activation, reject incompatible versions with setup guidance, and leave a recoverable installation on denial or interrupted upgrade. Upgrade or uninstall drains an active generation before replacing or removing its owner.

Homebrew ships a formula and resolves a qualified external Xray version. GitHub Releases supplies architecture-labelled archives with checksums and CLI/helper installation instructions. Cargo builds both executables from a tagged checkout with the lockfile. Document the external Xray prerequisite for archives and source builds. Ordinary package removal can leave system files behind, so document explicit tunnel uninstall before removing the CLI in every channel.

### Authority and session ownership

The helper authenticates the local peer using OS credentials and authorizes the enrolled user. Its narrow protocol admits one generation, derives allowed operations from its owned interface and session, and rejects arbitrary commands, executable paths, file writes and unrelated route mutations. It owns interface creation, address and MTU configuration, scoped DNS, routes and their cleanup. It hands a descriptor only to the authenticated session owner. Profile secrets and engine configuration stay on the user side.

The ordinary-user daemon resolves the pinned revision, performs VPN-specific preflight, and launches and reaps ordinary-user Xray with the inherited descriptor. Close all unused descriptor copies. Retain strict proxy input validation. Reject conflicting proxy or tunnel sessions without altering the serving generation. Use pure typed lifecycle transitions and explicit OS, clock and IPC boundaries consistent with ADR 0005.

### Routing and recovery

Resolve and establish the engine's outer path before diverting both address families and system DNS. Demonstrate that unrelated application traffic cannot use the outer path as a bypass, including traffic to the peer's address. Publish readiness only after the engine, both address families, resolver and forwarding checks succeed. On engine exit or underlay change invalidate readiness immediately. Re-establish a verified path within a bounded recovery deadline or drain the generation.

Give acquisition, cancellation, recovery and release explicit deadlines. Fence late replies by generation. Record sufficient ownership before mutation to reconcile partial setup, daemon/helper restart and client loss. An accepted session survives CLI exit. Restore only state still owned by the generation, preserve newer third-party changes, and retain outstanding releases for bounded retry. Report uncertainty and the next safe action without exposing paths, credentials or raw engine output.

## Qualification and release

On a recoverable Mac, start with one fixture host route and a controlled echo peer. Prove descriptor transfer, ordinary-user packet delivery, denial handling and restoration after forced interruption. Proceed to dual-stack full-tunnel trials only after that passes. Record versions, environment, triggers, deadlines, independent observations and cleanup under the [platform acceptance contract](../../specs/macos-platform-acceptance/spec.md). A failed or deferred trial leaves the affected combination unverified.
