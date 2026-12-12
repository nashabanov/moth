# Native client and shared control

## Context

MB-001–MB-004 and MB-006–MB-011 in add-macos-menu-bar-companion define product acceptance. Store snapshots expose named rows and ProfileRef. Host::inspect selects one pending or recent verification. The daemon keeps 32 completed attempts.

## Goals / Non-Goals

Keep effects in clients and existing resource owners. A pure Rust projection consumes typed snapshots. Swift renders sanitized values. Keep raw input out of the presentation process. Exclude automatic retries of mutations, privilege escalation and tunnel management.

## Decisions

### Platform and delivery

| Choice | Decision and reason |
| --- | --- |
| Native UI | Swift AppKit NSStatusItem and NSMenu with LSUIElement. Direct menu tracking and template drawing avoid a new Rust UI dependency. |
| Terminal | Open a fresh Terminal.app session via a fixed AppleScript handler with separate arguments. Use the bundled executable so Finder launch requires no shell PATH lookup for Moth. |
| Login | Manual launch only, consistent with the existing installation contract. |
| Build and distribution | Prefer a separate Homebrew source formula for installation and upgrades. Retain the versioned menu ZIP and SHA-256 file in CI for internal testing. The formula and CI use the same Swift build and locked release moth binary. |
| Signing | Sign the nested binary and app ad hoc by default. Keep Developer ID signing and notarization opt-in so releases can proceed without Apple credentials. |

### Distribution checks

The proposed `moth-menu` formula builds Moth.app from the release tag, depends on the qualified `moth-xray` formula and keeps the bundled client private to the app. Document a stable launch path through the formula's opt prefix. Verify installation, upgrade and removal alongside the independent CLI formula. Preserve manual launch and the user's catalog.

For internal ZIP verification, compute the SHA-256 checksum over the final ZIP. Verify the checksum before extraction, then check the nested signatures, bundle metadata, version and architecture. Before any future public ZIP distribution, test a browser download on a clean Mac, including Finder launch, Xray discovery and Terminal consent. Explain that a checksum detects changed bytes but does not establish publisher identity. Document Apple's per-app approval flow for trusted downloads when available. Keep Gatekeeper and quarantine intact.

Only an explicitly requested notarized build uses Developer ID. Sign nested code first and the app last with hardened runtime, timestamp and Apple Events entitlement and usage description. Notarize, staple, recreate the ZIP and compute its own checksum. Require ticket verification and Gatekeeper assessment for this variant. Never label an ad hoc artifact as notarized or silently substitute it after a signing failure. Keep credentials in release infrastructure.

### Presentation and actions

Use a private root client mode over bounded pipes with versioned typed messages. AppKit owns one child and closes stdin on quit. EOF stops polling and drops pending replies. Wait two seconds, then terminate and reap that child only. A crashed bridge invalidates state and offers explicit retry. The daemon survives either exit.

Poll existing_status and read the named catalog off the main thread once per second and on open. Coalesce pending refreshes. Discard replies older than the last action. Use existing transport deadlines. Treat initial confirmed absence as disconnected and contact loss after a live session as unavailable until authoritative recovery. Separate catalog errors from status errors. Disable stale rows. Never call Verify, Check or Observe to obtain latency.

Show the moth alone in system green when connected and in the native template tint when disconnected. Use monochrome template icons with an upward arrow, downward arrow, exclamation mark and slash for connecting, disconnecting, failed and unavailable respectively. Include accessibility titles. Render captured name independently of saved rows. Join successful measurements by exact ProfileRef and show original local date and time. Keep a confirmed survivor visible during switch failure. Use fixed fault guidance pointing to moth status.

On selection re-read the catalog, resolve from that snapshot and compare the selected reference. Reject stale actions. Submit Activate once through the existing launcher, including the ready no-op case. Down uses existing control only. Disable duplicate submissions until reconciliation. Refresh after success, rejection or uncertain outcome. Preserve the daemon's tunnel conflict handling and direct tunnel management to the CLI.

### Passive reads

Add a negotiated private read returning a coherent status, per-daemon random instance ID and latest successful duration and completion timestamp per revision from the 32 retained attempts. Bound the frame and validate version and peer. Legacy Status and Observe stay unchanged. Unsupported peers receive upgrade guidance. Never replace successful latency with failure elapsed time.

### Open in Terminal

Pass the absolute path of the bundled executable as a separate argument to the fixed handler. Shell-quote it and launch bare moth. Bound launch acknowledgement to ten seconds, reap the launcher on timeout and offer manual guidance on denial or ambiguity. Never replay a launch.

The base companion provides no diagnostic input transfer. See [integrate-menu-bar-diagnostics](../../integrate-menu-bar-diagnostics/proposal.md) for the separate integration and authorization review.

## Risks / Trade-offs

- Terminal automation can be denied. Test denial and shell metacharacters with a synthetic app path and names.
- Old peers lack the new reads. Preserve existing CLI operation and require an explicit compatible restart for full menu support.
- Signing and appearance depend on macOS. Record environment, trigger, independent observation and cleanup for each trial. Keep unexecuted trials unverified.

## Migration Plan

Deploy compatible control first. Test the bundle against matching and older daemons. Removing the accessory leaves catalog data, CLI installation and accepted sessions intact. No login item or persistent measurement store needs migration.
