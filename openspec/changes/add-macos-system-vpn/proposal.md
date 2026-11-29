# Proposal

## Why

Moth currently serves applications configured to use its loopback proxy. Users need to connect once from macOS System Settings and have applications that open their own sockets use the selected Moth profile too.

## What Changes

- Enroll a Moth VPN configuration with user consent. Support connecting and disconnecting from System Settings after the setup tool exits.
- Carry system-wide Internet traffic through the selected outbound, including IPv4, IPv6, TCP, UDP and DNS. Define how unsupported packets and interrupted forwarding are handled.
- Qualify the signed integration on an isolated Mac using independent traffic observations and verified cleanup.

## Capabilities

### New Capabilities

- `macos-system-vpn` covers enrollment, native lifecycle control, full-tunnel traffic handling and removal.

### Modified Capabilities

## Impact

Adds a signed macOS host and packet tunnel provider, a profile handoff and integration with the daemon-managed Xray process. The existing per-application proxy remains available. The signed provider's ability to reach the engine and carry traffic is unverified.
