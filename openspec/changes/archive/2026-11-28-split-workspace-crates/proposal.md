# Proposal

## Why

Moth’s single package lets its lifecycle model reach into configuration and observation modules that also perform I/O. Its engine and controller refer to each other directly. Cargo cannot check these boundaries or isolate controller tests from concrete engine, IPC and HTTP implementations.

## What Changes

- Organize the existing code as a Cargo workspace with explicit packages for the domain model, local IPC transport, daemon, Xray adapter (including its configuration schema), private path validation, profiles, terminal dashboard and the application entry point.
- Give each package a small typed API. Specify who owns a request, an accepted operation and each resource during cancellation and cleanup.
- Make allowed dependencies and public contracts verifiable in CI. Keep one lockfile and the current executable and wire protocol.
- On approval, replace the single-package instruction in AGENTS.md with the agreed dependency policy.

## Capabilities

### New Capabilities

None. The acceptance criteria concern Rust package boundaries.

### Modified Capabilities

None. The existing lifecycle, daemon, profile, subscription, observation and dashboard specifications supply the compatibility criteria.

## Impact

The migration affects Cargo manifests, Rust module paths, tests, CI and contributor guidance. The root package ships the single moth executable. Internal Rust callers migrate to the new factories and imports. Compatibility covers CLI commands and exit codes, IPC messages and existing catalogs. The three macOS research changes can proceed independently.
