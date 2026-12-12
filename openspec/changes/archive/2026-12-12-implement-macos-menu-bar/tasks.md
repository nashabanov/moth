# Implementation and acceptance

## 1. Presentation and control

- [x] 1.1 Start with a failing pure transition test for loss of control. Implement the root presentation model test-first for all six states, recovery, failed switch survivor, revision replacement, missing latency and original timestamps. Verify MB-001 to MB-003 and MB-011 with deterministic sequences.
- [x] 1.2 Test and add bounded passive reads with retained results and daemon instance identity. Verify two completed profiles during a third check, eviction, unsupported peers, malformed frames, no bootstrap or probe and unchanged public output. Document retention.
- [x] 1.3 Test and implement the private client bridge and refresh loop. Verify stale replies, catalog errors, bounded messages, EOF, child reaping and absence of raw configuration in messages and logs.
- [x] 1.4 Drive Activate and Down with two-profile tests. Independently confirm A to B to B preserves the final generation, edited clicks are rejected, uncertain replies never replay and disconnect waits for cleanup.

## 2. Native accessory

- [x] 2.1 Build the Swift AppKit accessory and local ad hoc bundle. Verify all six icon variants in light and dark appearances, menu updates, accessibility titles and windowless operation without a Dock icon. Document the local build.
- [x] 2.2 Test launch argument handling, denial and timeout before wiring Open in Terminal. Verify an interactive TUI on the existing generation from a path with spaces and shell metacharacters. Document permission recovery.
- [x] 2.3 Exercise MB-008 to MB-010 on macOS with CLI and TUI. Record independent observations of passive refresh, bidirectional updates, continued listener traffic after quit and correct relaunch after a switch.

## 3. Separate follow-up

Items 3.1–3.3 moved to [integrate-menu-bar-diagnostics](../../integrate-menu-bar-diagnostics/proposal.md). They do not gate the base menu release.

## 4. Distribution and integration

- [x] 4.1 Add the primary Homebrew source formula for Moth.app with the qualified Xray dependency. Document and test install, launch, upgrade, rollback and removal alongside the existing CLI. See the [local tap trial](acceptance.md#local-homebrew-tap).
- [x] 4.2 Run cargo fmt --check, cargo build --locked, cargo test --locked and python3 scripts/check-workspace.py. Review shared ownership and reconcile the product checklist against recorded macOS trials with environment, trigger, independent observation and cleanup.
- [x] 4.3 Build the versioned ad hoc signed menu ZIP and matching SHA-256 file in CI. Limit the GitHub release draft to the CLI archive and its checksum. Verify a release build without Apple credentials, reject a modified ZIP and check signatures, metadata, version and architecture after extraction.
- [x] 4.4 Document and test a downloaded ZIP on the operator-selected current Mac. Record checksum, Finder launch, Xray discovery, Terminal consent and cleanup. Document per-app approval for trusted downloads without disabling Gatekeeper or removing quarantine. Record untested cases as unverified. **Trial completed, ZIP acceptance failed at first launch.** See the [results and outstanding clean-Mac check](acceptance.md#downloaded-zip-retest).

### Optional notarized distribution

Developer ID is outside the standard release criteria. When explicitly requested, verify signing, notarization, stapling, the final ZIP checksum and Gatekeeper assessment. Record the result separately from the ad hoc build.
