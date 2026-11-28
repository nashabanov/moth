# Proposal

## Why

Profile activation uses a different request version from raw configuration startup. Profile switches and explicit destination checks can outlive a lost reply. The MVP needs package-level evidence that callers can distinguish an unavailable daemon, an incompatible peer and an uncertain command outcome.

## What Changes

- Exercise the profile and observation exchanges through fixed protocol fixtures and a local socket pair.
- Map existing tests to version negotiation, bounded input and sanitized failures. Add coverage for uncovered cases and correct demonstrated transport regressions within this crate.

## Capabilities

The existing daemon-control, connection-profiles and session-observations requirements define acceptance.

## Impact

One owner may edit `crates/moth-transport/**` and this change directory. The integration owner exercises the same interface through the root binary. Existing workspace dependencies are sufficient.
