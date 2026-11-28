# Proposal

## Why

An operator can change the session in a second terminal while the dashboard is open. The MVP needs crate-level evidence that navigation, passive refresh and explicit keyboard actions keep addressing the intended profile and session.

## What Changes

- Exercise action selection against catalog changes and status transitions using stable UUIDs, scripted inputs and the existing terminal test backend.
- Verify pending, offline and uncertain states using current display and IPC contracts. Repair only behavior shown to violate terminal-dashboard acceptance.

## Capabilities

The existing terminal-dashboard requirements define acceptance, including presentation of the existing session-observations fields.

## Impact

One owner may edit `crates/moth-tui/**` and this change directory. The root integration owner exercises the real terminal, binary and daemon together. Existing workspace dependencies are sufficient.
