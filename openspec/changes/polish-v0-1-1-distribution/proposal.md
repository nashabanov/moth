# Moth v0.1.1 — Distribution & Repository Polish

## Why

Homebrew installs a qualified Xray, yet a clean CLI installation needs a PATH adjustment to connect and both clients require a Rust build. The first screen of the README prioritizes transport details over trying the product, and the roadmap still describes the shipped release as pending.

## What Changes

- P0. Use the formula's stable dependency path after inherited PATH, keeping checked startup and explicit recovery. Prove the first connection from a fresh shell and the menu from a GUI login.
- P0. Align the two client packages, private workspace metadata, versioned examples and archive tests. Keep Xray 26.11.9 and existing release channels.
- P0. Lead with authentic product views or document missing captures. Consolidate installation, shorten compatibility, surface tunnel setup, record 0.1.0 as shipped and prepare user release copy.
- P0. Qualify changes against the existing release gates. Limit operational corrections to demonstrated failures with regression tests.
- P0. Build Apple silicon Homebrew bottles for moth and moth-menu inside the existing macOS release workflow. Stage verification without package writes. Require explicit owner approval for GHCR publication and verify clean installs without Rust. Retain source fallback and the CLI release archive.
- P0. Polish the existing dashboard and native menu, preserving keyboard control, revision identity and passive observation. Refresh both real captures and include the short Homebrew recipe.
- P1. Improve secondary presentation details and submit the manual About checklist for owner approval.

See the [audit and design](design.md) and [prioritized verification tasks](tasks.md).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `macos-platform-acceptance` adds evidence for bottled and source installations and the separate package promotion decision.
- `connection-lifecycle` adds deterministic packaged Xray selection before checked startup, including failure and upgrade behavior.

## Impact

The Rust adapter, Homebrew formulas, menu packaging, existing diagnostic text, manifests, guides and distribution fixtures are in scope. Preserve ADR 0005, existing daemon and helper protocols, deadlines, ownership, cancellation and release decisions. Only release tooling may use Homebrew’s OCI upload utilities. No application dependency, service, public API or data migration is planned.

This is a proposal for review. Approval to implement does not authorize commits, remote settings, tags, GHCR uploads or release publication. Keep the 0.2.0 and later roadmap intact.
