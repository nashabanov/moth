# Experiment design

## Context

Readiness is established at startup. Explicit checks record an HTTPS result and elapsed time, while traffic samples report the current sockets and observable discontinuities. Each observation describes a distinct point in the session.

## Goals / Non-Goals

Determine when to invalidate each observation and when explicit recovery is needed. Automatic reconnection, profile changes and system route management are separate product decisions.

## Decisions

Use a recoverable test Mac, a known proxy peer and an HTTPS origin on a controlled network. Record OS build, architecture, engine version and transition timestamps. Establish a baseline with an independent local proxy transaction and a uniquely identified request at the origin. Capture the daemon snapshot alongside both.

Exercise interface loss/restoration and a gateway change with the interface still up. Repeat during startup and an active session. Include a pending HTTPS check across a transition. Compare observation timestamps, elapsed deadlines, readiness, generation, traffic discontinuities and actual request delivery. Run a control interval without a transition. Record both wall-clock and monotonic timing where observable.

Interleave down or switch with a late result after the test path changes. Verify release of the old generation, absence of result leakage into its replacement and responsiveness after restoration. Restore the original test network and verify baseline connectivity.

## Risks / Trade-offs

For each observed transition, recommend which evidence to retain, invalidate or recheck and how long recovery took. Mark cases without reproducible independent observations as inconclusive.

## Disposition

Published loopback measurements cover peer outages, observation freshness, cancellation and resource cleanup. Guest interface loss, gateway replacement and restoration remain unverified. The original plan above records the study design. The remaining isolated trials moved to future acceptance. [Deferred macOS acceptance](../../../specs/macos-platform-acceptance/spec.md)
