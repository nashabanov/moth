# Proposal

## Why

The 0.1.0 review reproduced successful shutdown while a synthetic child retained a resource, contradictory proxy history after worker loss and misleading diagnostics after a daemon crash. A compatible helper can also be busy or unable to accept sessions. Users need reliable confirmation before assuming traffic has returned to its ordinary path.

## What Changes

- Track cleanup through worker loss and reconcile outstanding resources on explicit retry.
- Distinguish a refused stale endpoint from an absent daemon on passive requests.
- Verify global tunnel inactivity across runtime directories and recover interrupted helper removal on approved setup.
- Exercise failures on an isolated Mac before qualifying RC3. Check both Homebrew formulas against a cache containing the rehearsal tag.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `daemon-control` covers loss of a session worker, history and passive crash diagnostics.
- `macos-system-vpn` covers global release evidence and helper admission after interrupted removal.

## Impact

Affects the daemon, lifecycle controller, Xray process ownership, local transport, CLI, macOS helper, release checks and Homebrew tap. Keep existing CLI commands and status schema. Stable publication remains separate.
