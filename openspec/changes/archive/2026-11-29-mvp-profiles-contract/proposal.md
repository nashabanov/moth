# Proposal

## Why

Clients rely on a profile lookup yielding a reproducible session input after catalog edits. Milestone 3 needs a crate-local acceptance target for import and refresh before the root workflow exercises switching.

## What Changes

- Exercise saved JSON and generated VLESS inputs through the crate API.
- Verify atomic reconciliation of the supported plain and Base64 subscription feeds, including stale publication.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

This change verifies the existing [profile import](../../../specs/connection-profiles/spec.md) and [subscription refresh](../../../specs/subscription-refresh/spec.md) requirements at the crate boundary.

## Impact

The implementation owner writes only under `crates/moth-profiles/` and in this change. The root integrator owns CLI rendering, switching workflows and root tests.
