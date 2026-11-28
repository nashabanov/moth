# Design

## Context

The synchronous `Model` accepts lifecycle events and check completions. The asynchronous `Controller` publishes snapshots and runs an injected operation through `Effects`. Public consumers pass `Input` with a profile revision and read a `Snapshot` with generation, readiness, observation and outstanding ownership.

## Goals / Non-Goals

Verify reproducible event sequences across lifecycle and observation modules. Engine validation, socket probes, IPC encoding and switching between controllers have separate owners.

## Decisions

Use `tests/lifecycle.rs` for generation and check identity. Begin a new generation after confirmed release and deliver the old check completion and traffic sample. Compare the entire new observation state, including any pending check. Use synthetic check results with distinct times so an overwrite is visible.

Use the existing controller test runner and channels for caller loss, overlap and cancellation. Count check invocations to prove that sampling status does not start a new request. Keep deadlines at the runner/controller boundary. Preserve the existing typed faults and snapshot fields.

## Risks / Trade-offs

Wall-clock waits can obscure a race. Synchronize on an admitted operation and inject completion events or controlled time before assertions. A crate-local failure requiring changes in another crate goes to the integration owner with a reproducer.
