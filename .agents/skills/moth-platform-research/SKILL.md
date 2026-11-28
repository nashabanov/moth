---
name: moth-platform-research
description: Design, run and interpret Moth platform experiments involving proxy failures, network transitions or lifecycle recovery. Use when a claim needs independent measurements or a deferred acceptance scenario.
---

# Moth platform research

Choose the smallest fixture that can produce and independently observe the event under study. A separate Xray peer on loopback can stop or stall while Moth and the HTTPS origin keep running. To measure a macOS interface or gateway change, use a recoverable Mac or macOS guest whose network you control. Check for an available guest, compatible image and space for the running guest before downloading an image. For physical sleep, arrange a host window and keep the observer awake on another machine. Use the existing [platform acceptance criteria](../../../openspec/specs/macos-platform-acceptance/spec.md) when selecting a rig.

Order failures with observable events and bounded waits. For example, hold a HEAD response after the origin confirms receipt, wait for the client deadline, complete a fresh check in the same generation, then release the old response. Inspect which result and timestamp the daemon publishes. Record a server-side write as an attempted reply until client evidence confirms delivery. The [two-origin fixture](../../../openspec/changes/archive/2026-11-28-macos-sleep-network-changes/origin-failures/README.md) illustrates this sequence.

Correlate the CLI or TUI outcome with the daemon generation, readiness and check timestamps, and the independent origin's receipt of the matching request. Use opaque request labels. When reporting latency, name the start and end events and the clock. Compare an interrupted run with an uninterrupted control when attributing a change to the interruption.

After teardown, compare the daemon's outstanding ownership with independent observations of the child, listener and temporary snapshot. For suspected accumulation, repeat the lifecycle and report the run count and the stage at which descriptors or files were counted. A count after drain measures what survived cleanup.

When work is delegated, give each concurrent experiment its own output directory, private runtime and fixture ports. Use separate worktrees when edits would overlap. The coordinating agent checks the traces before aggregating results.
