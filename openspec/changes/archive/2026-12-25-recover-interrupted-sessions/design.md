# Design

## Context

The daemon waits for a worker that launches Xray. A worker exit can precede release of the packet descriptor. A private daemon endpoint represents only one runtime while launchd serves a system helper.

## Goals / Non-Goals

Preserve generation identity, bounded recovery and truthful status across a single owner failure. Keep the existing user and privilege boundaries. Simultaneous destruction of all owners and general process discovery are outside scope.

## Decisions

- Keep a surviving process owner for the engine and its private snapshot with a lifetime channel independent of worker completion. Establish supervision before launch. On channel loss cancel startup, settle late spawns, stop and reap the engine, then verify snapshot and helper cleanup. A PID or a free port alone cannot identify the original engine.
- Feed generation-bound evidence into pure lifecycle transitions. Preserve unconfirmed resources on timeout, cancellation or missing acknowledgement. Keep the existing cleanup deadline per attempt. Explicit down retries outstanding work only. Record completion from confirmed release. Preserve the existing worker fallback on daemon death.
- Add a bounded, authenticated helper query serialized with lease admission and journal reconciliation. Return busy or unknown on contention or unverifiable restoration. Keep version negotiation separate. Under the installer lock check admission independently of occupancy and repair a drained service after interrupted removal. Never restart a busy service as a health check.
- Preserve refusal details for passive requests. Keep existing verified recovery for explicit start, with no automatic mutation retries.
- Pin both tap formulas to the tested source commit after it exists, in a separate tap update. Exercise stale caches in a disposable tap with local refs. Avoid moving the public stable tag.

## Risks / Trade-offs

- A missing acknowledgement can block a new session. Provide actionable diagnostics and a bounded retry while retaining the owner.
- Older helpers may lack the query. Fail closed with setup guidance and test mixed versions.
- Route changes can disrupt a host. Limit destructive tests to disposable macOS runners with independent observation, deadlines and teardown on failure.

## Migration Plan

Deploy matching binaries through approved setup. Drain before rollback and reinstall the previous matched pair. Preserve profiles and unresolved restoration records. Keep stable publication separate from candidate verification.

## Implementation review

The daemon creates one process group per worker before submitting input and pins the same snapshot inode. On missing drain acknowledgement the daemon signals the group while its leader remains an unreaped direct child. After waiting for the leader, it uses signal zero only and requires group absence. macOS reaps orphaned descendants. The worker still owns normal engine termination on daemon loss. This assumes the qualified foreground Xray and utilities stay in the inherited group. The tunnel daemon and worker also pin the private DNS directory. A missing tunnel drain acknowledgement requires independent helper confirmation after group exit.
