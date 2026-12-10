# CLI-managed full tunnel on macOS

## Why

Moth's loopback proxy serves applications that opt into proxy settings. A terminal user should also be able to select a saved profile and carry ordinary application sockets and system DNS through it. The installation should suit an open-source CLI distributed through Homebrew, GitHub Releases and Cargo.

## What Changes

- Add an optional raw Darwin `utun` mode. Use `moth tunnel setup` to install a narrowly privileged service with administrator approval. Use `moth tunnel up PROFILE` and `moth tunnel down` as the enrolled user. Remove the service with `moth tunnel uninstall`.
- Keep the existing `moth up` proxy workflow independent of helper installation. Drive the tunnel entirely from the terminal, without a GUI, System Settings VPN entry, Network Extension entitlement or Developer ID enrollment as a tunnel prerequisite.
- Qualify one controlled route and recovery after interruption first. Qualify IPv4, IPv6, TCP, UDP, DNS and underlay changes before advertising a full tunnel.
- Deliver Homebrew first after qualification, then release archives and Cargo installation from source, with the same explicit helper setup across channels.

## Capabilities

### New Capabilities

- `macos-system-vpn` covers CLI tunnel setup, activation, forwarding, recovery, upgrades and removal.

### Modified Capabilities

## Impact

A qualified macOS system tunnel is required for 0.1.0. Prepare unprivileged executable contracts first, then qualify one route on a recoverable Mac before enabling full-tunnel routing.

Adds a macOS helper, a protected installation and local control channel, and tunnel-specific descriptor handoff to the existing external Xray engine. Moth owns route and resolver recovery. Existing measurements establish configuration parsing. Source review confirms the inherited descriptor entry point. Packet delivery, required privileges and reliable restoration remain unverified.
