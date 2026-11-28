# Proposal

## Why

The expanded MVP needs a crate-local acceptance result for the generation model used by profile switching, checks and traffic observations. These behaviors already exist and consumers can work against the current Rust API.

## What Changes

- Map generation identity, check admission and traffic isolation to deterministic tests in `crates/moth-core/`.
- Close demonstrated gaps at the controller or pure model boundary and hand the evidence to the integration agent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Acceptance uses the existing *Observable controller commands*, *Serialized ownership*, *Explicit serialized switch*, *Generation-scoped traffic samples* and *Observable check progress* requirements.

## Impact

One owner for `crates/moth-core/**` and this change. Preserve the current `lifecycle`, `controller` and `observations` APIs. The daemon and Xray agents consume these interfaces from the common base.
