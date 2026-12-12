# Ship the macOS menu bar companion

## Why

The planned macOS menu needs a native client that can recover the running profile and measurements even after catalog edits or client exit. A single status reply currently exposes at most one verification.

## What Changes

- Build a windowless AppKit accessory backed by a private client mode of the bundled Moth executable. Apply MB-001–MB-004 and MB-006–MB-011 from [the product proposal](../2026-12-12-add-macos-menu-bar-companion/specs/macos-menu-bar/spec.md) and track their acceptance there.
- Add bounded private reads of retained latency. Keep raw configuration out of the menu.
- Launch the interactive TUI in Terminal.app.
- Make a Homebrew source formula the primary installation path for the manually launched app. Keep the existing CLI formula independent.
- Keep the ad hoc signed menu ZIP and its SHA-256 checksum as CI artifacts only. Publish only the CLI archive and checksum through GitHub Releases. Developer ID signing and notarization are optional.
- Exclude profile management, login registration, a second engine supervisor, custom probes and changes to public CLI output.

## Capabilities

### New Capabilities

The product proposal owns the macos-menu-bar requirements. This change adds the supporting daemon contract.

### Modified Capabilities

- `daemon-control` gains passive revision measurements.

## Impact

Root command composition, macOS build scripts, Homebrew packaging, release automation, transport, daemon admission and integration tests change. AppKit stays outside Cargo. Existing clients retain their wire operations. The base release is independent of [integrate-menu-bar-diagnostics](../../integrate-menu-bar-diagnostics/proposal.md), which owns MB-005 and the diagnostic handoff. The standard distribution checks must run without Apple signing credentials.
