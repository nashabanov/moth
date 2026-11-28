# Experiment design

## Context

The controller tracks generations and cleanup obligations in memory. Normal shutdown reaps owned children and releases private files and the endpoint. A crash can leave a live listener, private snapshot or stale socket after the original owner disappears.

## Goals / Non-Goals

Identify recoverable resources, evidence available after restart and cases requiring operator intervention. Automatic takeover and production persistence require a later design.

## Decisions

Launch a distinct fixture daemon and observer in a disposable environment. Keep a private manifest of fixture resources for teardown and as an independent reference. Hide the manifest from the candidate recovery logic. Use synthetic credentials and retain only sanitized evidence.

Inject child exit and supervisor exit separately at acquisition boundaries: after snapshot creation, during validation, after spawn, after readiness, during switch and during release. Record what the next client and daemon see, whether a new up can conflict with an existing child and whether repeated recovery converges.

Evaluate candidate evidence against same-user decoys, reused paths, substituted socket or file identity, mismatched process start identity and a concurrent new daemon. Simulate PID reuse deterministically where natural reuse is impractical. A PID, filename or executable name alone cannot establish ownership. Preserve ambiguous resources and record a diagnostic the operator could act on.

## Risks / Trade-offs

A fresh process can observe state that changes before cleanup. Include a replacement between identification and attempted release. Classify each resource as demonstrably reclaimable, operator-assisted or unresolved. Require zero interference with decoys, confirmed cleanup and repeatable outcomes before proposing automatic recovery.
