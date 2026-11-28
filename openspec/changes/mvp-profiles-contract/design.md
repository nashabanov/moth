# Design

## Context

The catalog persists profile bytes and their execution directory. `Store::lookup(Uuid)` returns a core `Input` tagged with the profile ID and revision. Existing root tests exercise many paths through independent clients. The package suite can also exercise the point where a pending subscription result attempts publication after an intervening catalog edit.

## Goals / Non-Goals

Cover the producer contract for CLI and TUI consumers. The daemon owns admission and switching. The Xray adapter owns the schema validator consumed by profile import.

## Decisions

Use existing `catalog::{Profile, Store}`, `vless::parse` and `subscription::{add, refresh, remove}` signatures and catalog format. Test plain and Base64 feeds at the private parse and publish boundary. Hold a parsed result, publish a later revision or remove the source, then attempt the old publication. Assert on reopened store contents and already captured inputs. This sequence gives deterministic ordering and requires no live provider.

The root owner can exercise fetch, refresh and switch with the existing HTTPS fixture in `tests/fixtures/profile_feed.py`. All work can start against the current workspace. Hand off the package test names, results and any consumer-facing mismatch to the integrator.

## Risks / Trade-offs

An HTTPS fetch can outlive the catalog revision it read. Preserve the 15-second request timeout, 2 MiB body bound, 1,000-entry bound and revision check under the writer lock. Use synthetic credentials and confirm displayed errors contain only a safe stage and optional entry number.
