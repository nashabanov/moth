# Foreground connection

## Why

Before adding a daemon, establish what a successful connection means and prove that the supervisor can release everything it acquires.

## What Changes

Accept an existing self-contained Xray JSON file with one VLESS or Trojan outbound, discover and check the installed engine, validate the input, supervise one process, negotiate SOCKS5 locally, expose status and drain owned resources on shutdown.

The foreground host uses three in-process controller operations. `Up(input)` succeeds when the owned live child's loopback listener negotiates SOCKS5 without authentication. `Status()` reports the latest observed state while work is in flight. Local readiness is timestamped and end-to-end reachability stays untested. Accepting `Down()` during startup cancels pending start replies immediately. Shutdown succeeds only after all in-flight acquisitions settle and all releases are confirmed.

Keep a pure lifecycle model, a controller that serializes decisions and owns each generation's work, concrete effect implementations and a foreground CLI in one Cargo package. Develop each behavior test-first. The first contract test stops a session during spawn and delivers the child handle after cancellation.

## Capabilities

### New Capabilities

- `connection-lifecycle` defines session ownership, observable readiness, failure and cleanup.

### Modified Capabilities

None.

## Impact

One Rust package, a foreground host and an external executable. The proposed slice excludes TUI, TUN, subscriptions, VLESS import, automatic failover, managed runtime, Xray gRPC, SwiftUI and split tunneling. It requires neither privileged operations nor system proxy changes.
