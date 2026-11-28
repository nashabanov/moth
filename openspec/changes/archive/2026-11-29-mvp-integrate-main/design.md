# Design

## Context

The root executable already connects Clap, profile resolution, transport, daemon startup and the TUI. The production edges follow [ADR 0005](../../../../docs/adr/0005-workspace-boundaries.md). Existing integration tests exercise workflows which span several library owners.

## Goals / Non-Goals

Start all library packages from one reviewed revision containing the proposals. Each owner may use the other packages at that revision through their existing APIs. The private path checks in `moth-user-paths` are a shared prerequisite already covered across both consumers by `unsafe_ancestor_is_rejected_by_both_private_stores`.

## Decisions

| Parallel change | Exclusive implementation scope | Handoff to the root package |
| --- | --- | --- |
| `mvp-core-contract` | `crates/moth-core/` | Generation, cancellation and observation state |
| `mvp-xray-contract` | `crates/moth-xray/` | Checked engine input, local proxy readiness, check and traffic effects |
| `mvp-profiles-contract` | `crates/moth-profiles/` | Stable IDs, atomic catalog refresh and pinned activation input |
| `mvp-transport-contract` | `crates/moth-transport/` | Compatible bounded exchanges and sanitized errors |
| `mvp-daemon-contract` | `crates/moth-daemon/` | Serialized admission and client-independent operation ownership |
| `mvp-tui-contract` | `crates/moth-tui/` | Passive dashboard, explicit user actions and terminal restoration |

Use one branch or worktree per owner. Each also owns the task checklist in its change. Each handoff identifies the common base, reviewed revision, scenarios, package test commands and outcomes, and any remaining integration-only verification. A passing existing assertion is evidence. A missing assertion warrants a focused test. A behavior fix requires reproducing the defect first.

The integrator can run the baseline and prepare root tests concurrently. Only the integrator combines accepted revisions, resolves root wiring, runs shared fixtures and merges the verified result into `main`. Route a failed library assertion back to its owner with the failing command. If a fix requires changing a public boundary, reconcile the affected proposals before either owner implements the change.

## Risks / Trade-offs

- Shared fixtures can contend for port 1080. Run installed-engine workflows serially on the integration host.
- Package tests can pass while a pinned revision, exit code or observation is lost in the CLI. Exercise the packaged binary from independent clients and assert the visible result.
- A missing macOS tool or engine leaves installed-engine acceptance pending. Record the missing prerequisite and run it on a matching host before claiming that coverage.
