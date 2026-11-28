# Design

## Context

`Host` owns an active controller, a staged candidate and admission state. `dispatch` maps verified `Request` values to the host and returns `ipc::Status` or a typed error. The root crate calls `serve()`. Candidate preparation uses the pinned `Input` from the request and the Xray runner's existing ready and launch channels.

## Goals / Non-Goals

Verify daemon decisions while the active session, candidate and reply waiters can settle independently. Engine protocol exchanges, catalog resolution, socket framing and command parsing belong to other owners.

## Decisions

Exercise the existing private `Host::switch_with` fixture with independently controlled preflight and launch. Reject a candidate before its ready signal and inspect the active generation, profile and readiness. After preflight, require confirmed old drain before candidate launch. Drop the requesting waiter and observe through a separate request.

Use `dispatch` for read-only status and observation during a suspended check. Expect old progress until the active controller changes and fresh observation state on the replacement. Use the existing lifecycle fault mapping for cancellation, conflict, failed launch and partial cleanup. Recovery retries through explicit down.

## Risks / Trade-offs

A test that only inspects the final phase can miss a brief overlapping launch. Gate the instant of candidate launch on old release and record both events. Use channel-driven tests to cover races without a live daemon, system signals or root fixtures. The integration owner verifies real process and socket boundaries.
