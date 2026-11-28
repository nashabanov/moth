# Investigate network transitions

## Why

A session can stay locally ready while a previously checked destination becomes unreachable after a network change. The dashboard currently shows measurements tagged with the generation and observation time. Which evidence remains valid across those transitions?

## What Changes

Measure interface loss and gateway changes during startup and a connected session. Compare local readiness, explicit destination checks, traffic samples and command deadlines against independent observations. Produce a freshness and recovery decision table.

## Capabilities

This research change produces experimental evidence. Product behavior and published capability requirements are unchanged.

## Impact

The experiment uses a controlled peer and an isolated, recoverable macOS host. Findings guide any future changes to lifecycle events, IPC observations and TUI presentation.

## Disposition

Published loopback measurements cover peer outages, observation freshness, cancellation and resource cleanup. Guest interface loss, gateway replacement and restoration remain unverified. The original plan above records the study design. The remaining isolated trials moved to future acceptance. [Deferred macOS acceptance](../../../specs/macos-platform-acceptance/spec.md)
