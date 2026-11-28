# Proposal

## Why

The same Xray adapter validates generated profiles, starts checked sessions and reports proxy observations. Milestones 3 and 4 need an independently testable boundary between engine effects and the controller.

## What Changes

- Exercise config validation and gated preflight against the supported engine contract.
- Verify attributable SOCKS5/HTTP readiness, bounded checks and process-scoped traffic evidence.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

This change verifies the existing [lifecycle](../../../specs/connection-lifecycle/spec.md) and [observation](../../../specs/session-observations/spec.md) requirements at the crate boundary.

## Impact

The implementation owner writes only under `crates/moth-xray/` and in this change. The root integrator owns installed-engine workflows and application composition.
