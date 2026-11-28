# Proposal

## Why

Switching from a terminal and observing from another client rely on the daemon's admission order. An isolated daemon acceptance result lets the integration agent compose independently verified libraries.

## What Changes

- Exercise handoff, down and inspection through the existing daemon host and request dispatcher.
- Close demonstrated daemon-local gaps and deliver the accepted request outcomes to the integration agent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Acceptance uses *Explicit serialized switch*, *Client-independent ownership*, *Daemon shutdown* and *Observable check progress* in the accepted product specs.

## Impact

One owner for `crates/moth-daemon/**` and this change. Preserve `serve()`, the transport request and status types, and the core and Xray runner boundaries. Root command wiring and system tests belong to the integration agent.
