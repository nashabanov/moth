# Proxy observation and terminal control

## Why

A ready SOCKS listener answers whether a local client can negotiate. Users also need to connect HTTP-only tools, check a destination through the active profile and see whether traffic is moving. Today these questions require separate tools that do not share the daemon's generation identity.

## What Changes

- Accept an explicit loopback HTTP proxy inbound in supported JSON. Preserve the single-listener model and the SOCKS5 default for generated profiles.
- Offer an explicit HTTPS reachability check through the active proxy and report elapsed request time. Publish generation-scoped observations and process traffic counters to scripts.
- Add a minimal terminal client for inspecting status and traffic, selecting a profile, starting, switching and stopping. The daemon keeps ownership across client exit.
- Keep privileged networking, TUN, system proxy configuration and crash restoration in the separate research track.

## Capabilities

### New Capabilities

- `session-observations` covers on-demand reachability, measured latency and traffic statistics.
- `terminal-dashboard` covers interactive observation and control of the shared session.

### Modified Capabilities

- `connection-lifecycle` extends checked startup and protocol-specific readiness to a single HTTP inbound.

## Impact

The config reader, engine probe, daemon and IPC client gain typed endpoint and observation contracts. CLI and TUI share those contracts. Existing catalog files, generated VLESS configs and legacy status replies remain readable. Verification uses local origin servers and a separately selectable Xray 26.11.9 suite on macOS.
