# Moth roadmap

This is the authoritative product direction. [Current OpenSpec capabilities](../openspec/specs/README.md) define today's contracts. [Active changes](../openspec/changes/) are proposals for review. Archived experiments describe the versions they tested. Milestones express sequence, without calendar commitments.

| Status | Meaning |
| --- | --- |
| Implemented | Available in the current product. Release qualification is tracked separately. |
| Implemented but awaiting qualification | Available, with named acceptance gaps affecting a release claim. |
| Planned | Intended milestone scope pending proposal review. |
| Exploratory | A question or candidate requiring evidence and a product decision. |
| Explicitly deferred | Outside the stated milestone, with no implicit delivery commitment. |

## v0.1.0 — Foundation and release stabilization

**Goal** — Release the existing macOS client with trustworthy status, accountable cleanup and reproducible installation. Feature freeze is in effect.

**Implemented**

- Named profiles in a private editor transaction, URL and local JSON inputs, pinned revisions, explicit switch with preflight, legacy review and static migration. [Profile contract](../openspec/specs/connection-profiles/spec.md)
- External Xray 26.11.9, local SOCKS5 and HTTP, VLESS and Trojan across raw TCP, WebSocket, HTTPUpgrade, gRPC, XHTTP and mKCP with [documented combinations and exclusions](share-link-matrix.md).
- Shared per-user daemon, explicit start and shutdown, versioned status, CLI, inline selection, TUI, bounded logs, actionable errors and explicit HTTPS ping for active or isolated revisions. Local readiness and remote evidence remain distinct.
- CLI-managed system tunnel with enrolled helper, route and DNS ownership and ongoing forwarding checks. The optional AppKit menu observes shared state, switches proxies, shows retained latency and opens the TUI. See [tunnel](../openspec/specs/macos-system-vpn/spec.md) and [menu](../openspec/specs/macos-menu-bar/spec.md).

**Implemented but awaiting qualification** — Recovery under real power, network and process interruptions, mixed-client races, and the complete public install lifecycle. The [rig](../crates/moth-tunnel-helper/tests/macos/RIG.md) records arm64 macOS 26.7.2 and 26.7.3 tunnel evidence. The [menu report](../openspec/changes/archive/2026-12-12-implement-macos-menu-bar/acceptance.md) distinguishes local macOS 27.0.1 trials from public Homebrew. These support different claims.

**Planned scope and dependencies** — Qualify the frozen candidate with pinned engine, recoverable Mac, independent peer and console, Homebrew CLI and menu formulas, CLI archive and locked source build. Include the approved [MIT license](../LICENSE) in packages. OpenSpec change `prepare-v0-1-0-release` tracks review and evidence separately.

**Non-goals and explicitly deferred work** — No new protocols, subscriptions, diagnostic workspace, automatic reconnection, policy routing or new GUI. The menu ZIP stays internal to CI. Public ZIP distribution and notarization are deferred.

**Completion** — No unresolved P0, verified recovery and removal, green candidate CI, tested documentation, recorded limits, successful tagged installs and matching release bytes and checksums.

## v0.2.0 — Profiles, subscriptions and connectivity compatibility

**Goal** — Let users maintain provider-supplied profiles alongside their own and understand which inputs can carry traffic.

**Dependencies** — Preserve the released editor, last valid snapshot, explicit activation, stable identity of a serving revision and private storage. The [original subscription proposal](../openspec/changes/archive/2026-11-28-connection-profiles/proposal.md) predates the [retirement of subscription commands](../openspec/changes/archive/2026-11-29-simplify-terminal-experience/proposal.md). Legacy managed entries become static copies. Neither that history nor the responsibility listed in [ADR 0005](../openspec/adr/0005-workspace-boundaries.md) provides a current refresh contract.

### Planned proposal boundaries

| Proposal | Scope and decisions to settle | Observable completion |
| --- | --- | --- |
| Profile ownership and reconciliation | Define manual versus provider ownership, stable identity across rename and reorder, duplicate names, local edits, removal and behavior when a serving entry disappears. Decide how to expose provenance and whether legacy static copies can be linked explicitly. | Replay add, rename, collision, deletion and concurrent editor save. No silent overwrite or loss of local edits. A running revision stays identifiable and usable until explicit user action. |
| Subscription import and refresh | Build on the ownership rules. Define registration, explicit update, last successful state, removal and safe errors. Choose supported formats and providers, credentials, redirects, network path, limits, timeout, cancellation and policy for mixed valid/invalid responses. Decide where users manage sources. | Exercise controlled successful, unchanged, malformed, empty, oversized, interrupted and conflicting updates. Verify consistent publication, recoverable last valid data, no sensitive output, no implicit switch and clear stale/error feedback. |
| Evidence-backed connectivity compatibility | Maintain a separate queue of real rejected exports and peer failures. Decide which settings, clients, engine versions and proxy/tunnel combinations merit trials. Keep the existing matrix as the regression baseline. | Each accepted addition has decoded settings, checked launch, independent delivery, applicable negative controls and cleanup. Document unsupported combinations and demonstrate existing links and JSON still work. |

**Exploratory** — Plain and Base64 provider lists from historical work are candidate fixtures. Excluded options in the compatibility matrix need independent peer evidence. No additional scheme or provider is promised.

**Non-goals** — Recreating removed UUID commands, replacing the editor, automatic failover, policy routing and structured diagnostic reports. Scheduled refresh is explicitly deferred pending a separate decision on background work.

**Completion** — Demonstrate the three outcomes above together with a serving session, a failed refresh and a later explicit selection from a successful update. Verify persistence after restart and rollback to known valid data.

## v0.3.0 — Structured diagnostics and diagnostic reports

**Goal** — Explain a failed connection with attributable evidence that can be reviewed offline while the serving session continues.

**Dependencies** — Use the current pinned profile matrix, including accepted v0.2 additions. Reconcile the original 28-case reference in diagnostics tasks with the [expanded inventory](share-link-matrix.md) of 62 cases plus 65 option cases before sizing trials. Retain ordinary ping, logs and sanitized errors. These already exist independently of structured diagnosis.

### Planned proposal boundaries

1. Continue [add-network-diagnostics](../openspec/changes/add-network-diagnostics/proposal.md) as the shared contract. Review isolated snapshot lifetime and cancellation first, then route-aware controls, proxy and destination observations, competing explanations, confidence and missing evidence. Distinguish failed measurement from evidence that a profile failed. Review any workspace boundary change with ADR 0005.
2. Within that proposal keep report and presentation acceptance distinct. Define canonical versioned JSON, deterministic replay, disclosure and private export. Check CLI output, focused terminal inspection and offline report against the same synthetic complete, partial and cancelled attempts. Avoid parallel report formats with conflicting findings.
3. Keep [integrate-menu-bar-diagnostics](../openspec/changes/integrate-menu-bar-diagnostics/proposal.md) separate and dependent on the first two slices. MB-005 requires review of the authorized private handoff and exact active daemon instance, generation and revision, even after catalog deletion. Keep secrets out of menu state and arguments.

**Decisions still needed** — Approve default external control destinations, consent and route behavior, including an active system tunnel. Review retained fields, sharing risks, compatibility lifetime of the report schema and whether the menu handoff meets the privacy boundary. The proposals contain candidate choices pending review.

**Exploratory** — Additional probes and confidence rules require reproducible controls for contradictory or missing evidence.

**Non-goals** — Continuous monitoring, packet capture, remote administration, automatic repair and changing the meaning of ping.

**Completion** — Reproduce a local, peer and origin failure separately. Verify attribution or explicit uncertainty, stable replay, no secret disclosure or external report requests, cancellation and resource cleanup while primary delivery continues. Confirm menu admission rejects stale identities and the same evidence reaches the terminal.

## v0.4.0 — Automated connection management and recovery

**Goal and planned scope** — Reduce manual recovery for agreed failure classes while keeping users in control. Existing cancellation, release retries and tunnel readiness checks remain the foundation.

**Dependencies and exploratory decisions** — Use real incident and diagnostic evidence to select eligible failures, user consent, stop conditions and interaction with network changes. Decide whether any profile substitution is acceptable.

**Non-goals** — Unbounded retries, overriding explicit disconnects or reclaiming resources on ambiguous identity.

**Completion** — Controlled interruptions show the agreed response, visible reason and bounded termination. Explicit stop wins, and an unavailable network or server leaves no unmanaged work.

## v0.5.0 — Routing and policies

**Goal and planned scope** — Let users express and verify selected traffic and DNS behavior beyond the current system tunnel.

**Dependencies and exploratory decisions** — Build on measured dual-stack behavior, recovery semantics and coexistence trials. Decide policy granularity, precedence, conflict handling and what happens when the intended path is unavailable.

**Non-goals** — Reimplementing Xray or promising universal coexistence with other network owners.

**Completion** — Independent receipts and DNS observations demonstrate each supported decision, including conflicts and failures. Removing a policy restores connectivity and preserves newer third-party settings.

## v1.0.0 — Product and contract stability

**Goal and planned scope** — Define the stable user workflows and compatibility expectations for configuration, CLI, status, reports, upgrades and recovery.

**Dependencies and exploratory decisions** — Use earlier milestone experience to select supported environments, public surfaces, migration windows and deprecation policy.

**Non-goals** — Freezing internal implementation details or promising unqualified platforms.

**Completion** — Published compatibility rules match tested upgrades and recovery from supported prior versions. Users can identify incompatible data, follow documented migration and verify removal without losing saved inputs.
