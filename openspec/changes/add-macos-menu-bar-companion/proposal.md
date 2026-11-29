# macOS Menu Bar Companion

**Status** Planned / Post-MVP · **Priority** P2 · **Type** Native macOS companion application

## Why

Moth users should be able to see whether their proxy is connected and switch profiles without keeping a terminal open. A menu bar item puts these frequent actions within reach while the CLI and TUI remain available for detailed work.

## What Changes

- Show connection state in the menu bar, with the active profile and last measured latency in the menu.
- List saved profiles, activate or switch with one selection, and disconnect through the shared controller.
- Open the interactive TUI or the detailed result of an isolated diagnostic session in the user's terminal.
- Reflect changes made by other clients, including failures and loss of contact with the daemon. Closing the companion leaves the session running.

## Capabilities

### New Capabilities

- `macos-menu-bar` covers the native status item, menu actions, terminal handoff and synchronization with other Moth clients.

### Modified Capabilities

## Impact

The companion consumes the shared profile catalog, daemon lifecycle and verification results. Isolated diagnostics for the active revision need a shared entry point before the menu action can ship. The implementation proposal will settle platform integration and delivery choices. Product code and packaging are outside this planning change.
