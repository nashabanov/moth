# Proposal

## Why

Milestones 3 and 4 already ship through the root `moth` binary. Their inclusion in the MVP needs one owner to accept the six library handoffs and verify that independent clients still agree on the running session.

## What Changes

- Give the root package owner the cross-crate workflows, CLI composition and final merge into `main`.
- Use the existing profile, subscription, HTTP and dashboard workflows as acceptance evidence. Fix a root integration defect only when a test demonstrates one.

## Capabilities

The accepted connection-profiles, subscription-refresh, session-observations, terminal-dashboard, daemon-control and connection-lifecycle specifications define the expected outcomes. This change coordinates acceptance of those contracts and uses `skip_specs`.

## Impact

The integrator owns `src/`, root `tests/` and shared workspace files for any necessary integration edits. Library source and package-local tests belong to their respective proposal owners. CLI arguments, exit codes, catalog data and IPC versions are compatibility constraints.
