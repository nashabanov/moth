# Investigate macOS TUN and required privileges

## Why

Can the pinned Xray executable carry traffic through a disposable macOS tunnel, and which operations actually require additional authority? Moth currently supervises one unprivileged loopback proxy. A positive answer needs both a working packet path and verified cleanup.

## What Changes

Trace the Darwin build path for Xray 26.11.9. Run a controlled transfer on an isolated macOS system, map permissions per operation, and record the narrowest working privilege boundary. The deliverable is a feasibility report for a later implementation decision.

## Capabilities

This research change produces experimental evidence. Product behavior and published capability requirements are unchanged.

## Impact

The experiment touches a fixture interface and a route to a synthetic destination on the test system. Production configuration, daemon privileges and routine CI retain their current contracts.

## Disposition

Source tracing, binary identification and config validation are complete. Runtime authority, packet transfer and restoration remain unverified. The original plan above records the study design. The remaining isolated trials moved to future acceptance. [Deferred macOS acceptance](../../../specs/macos-platform-acceptance/spec.md)
