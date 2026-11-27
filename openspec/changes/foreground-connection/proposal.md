# Foreground connection

## Why

Before adding a daemon, establish what a successful connection means and prove that the supervisor can release everything it acquires.

## What Changes

Accept an existing Xray JSON file, discover and check the installed engine, validate the input, supervise one process, negotiate SOCKS5 locally, expose status and drain owned resources on shutdown.

## Capabilities

### New Capabilities

- `connection-lifecycle` defines session ownership, observable readiness, failure and cleanup.

### Modified Capabilities

None.

## Impact

One Rust package, a foreground host and an external executable. The proposed slice excludes TUI, TUN, subscriptions, VLESS import, automatic failover, managed runtime, Xray gRPC, SwiftUI and split tunneling. It requires neither privileged operations nor system proxy changes.
