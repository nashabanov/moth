# Run isolated diagnostics from the macOS menu bar

## Why

A running session may outlive its saved profile. Users need to diagnose the exact serving revision without disturbing its listener or exposing its configuration to the menu.

## What Changes

- Add Run Diagnostics for a confirmed ready profile and open the detailed result in Terminal.app.
- Revalidate the captured daemon instance, generation, profile ID and revision at admission. Use the retained input even after catalog removal.
- Delegate the isolated attempt, cancellation, cleanup and reporting to the coordinator from `add-network-diagnostics`. Preserve the existing ping contract.
- Keep secret transfer disabled until that coordinator and its report are available and the private handoff has been reviewed.

## Capabilities

### New Capabilities

The base menu capability is defined by `add-macos-menu-bar-companion`.

### Modified Capabilities

- `macos-menu-bar` adds MB-005 and its terminal and isolation scenarios.
- `daemon-control` adds guarded admission for the captured active revision.

## Impact

This follow-up depends on the menu and bridge from `implement-macos-menu-bar` and the shared coordinator and report from `add-network-diagnostics`. The base menu can ship independently. The integration affects AppKit actions, the private terminal entry, transport and daemon admission. It leaves public CLI syntax, catalog format, ordinary ping and distribution unchanged.
