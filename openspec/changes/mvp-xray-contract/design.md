# Design

## Context

The adapter exports `config::endpoint`, `config::read_input` and `run(input, effects, gate)`. It owns the Xray child, temporary snapshot and short-lived helpers. Tests in `engine.rs` cover interrupted ownership inspection, cleanup retries and sampler reaping. The root peer and dashboard fixtures already test live protocol traffic.

## Goals / Non-Goals

Exercise the contract profiles consume for validation and the runner contract the daemon supplies to core. Core owns snapshot aggregation, generation checks and check admission. Supported engine compatibility stays at Xray 26.11.9.

## Decisions

Use existing core events, faults and cancellation channels. Validate the same private input used for launch. Successful gated preflight signals its caller and waits for permission before spawning. Readiness requires the expected protocol response plus ownership of both the listener and accepted socket. Explicit HTTPS checks use SOCKS5 remote name resolution or HTTP CONNECT, validate TLS, accept 2xx and return a sanitized outcome. Samples carry optional counts for the live child PID. Exercise zero, unavailable and malformed evidence with synthetic sampler records.

Use existing crate fixtures for effect-level tests and summarize passing root coverage wherever an installed engine is essential. The root integrator owns `tests/fixtures/profile_peer.py` and `dashboard_workflow.py` and executes them against the combined workspace. Hand off the covered paths, package results and any interface mismatch.

## Risks / Trade-offs

Probe and sampler cancellation can race child exit. Settle each helper and snapshot acquisition and keep failed release accountable for retry. Local readiness has a ten-second startup deadline independently of the explicit ten-second remote check. Keep tests isolated from real endpoints, host routes and credentials.
