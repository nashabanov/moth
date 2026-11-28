# Moth product baseline

## Vision and problem

Developers who already use Xray need to know whether a connection is usable, what failed and who owns cleanup. Starting a binary by hand leaves each terminal script to infer readiness and coordinate shutdown. Moth gives terminal users one local authority over that lifecycle.

## Audience and core use cases

A developer starts a known configuration and checks whether a tool can use its local proxy. A script reads machine-readable status and reports a failure. A daily user closes the interface, later opens another client and switches profiles through the same daemon.

## Accepted principles and boundaries

macOS first, terminal first, reliability first and local first. Favor native platform behavior and a small command surface. The daemon is the product. The interfaces are just clients.

Rust with Tokio owns the control plane. The official external Xray-core process handles network traffic. CLI (Clap), TUI (Ratatui and Crossterm) and a possible native SwiftUI client reach the independent daemon through a Unix domain socket. App configuration uses TOML and Xray consumes JSON. Use mise for development and prefer Homebrew for distribution. See the [accepted decisions](adr/).

## MVP scope and milestones

The MVP covers all four milestones.

1. Review the lifecycle contract. Demonstrate one foreground session using an existing JSON file, an installed engine and a local SOCKS5 readiness check.
2. Move ownership into a user daemon. Deliver independent up, status and down invocations and machine-readable status. Verify disconnecting a client leaves the session intact.
3. Introduce profiles, server switching, VLESS links and subscription refresh including 3x-ui. Exercise VLESS, REALITY, XTLS Vision and XHTTP configurations against supported engine versions.
4. Extend proxy support to HTTP, add latency and reachability diagnostics, traffic statistics and a minimal TUI.

The [research plan](research.md) tracks the separate macOS experiments for TUN, system routing and crash restoration.

## Non-goals

Developing protocols, forking Xray, embedding Go through FFI and designing a generic engine framework are outside the architecture. The MVP excludes privileged networking, automatic failover, managed engine downloads and GUI work.

## Assumptions, risks and open questions

The proposed first slice assumes one trusted, self-contained configuration and a single unambiguous loopback SOCKS listener. Local readiness suffices for the first slice. Remote reachability requires independent evidence. Process attribution, orphan handling and engine CLI drift can undermine status or cleanup. Platform networking may require privileges and can conflict with existing routes.

Which engine versions and macOS releases pass the contract suite? What evidence will permit safe orphan reconciliation? Which IPC framing, authorization, persistence and service registration fit daemon requirements? Which license should the owner select before distribution? See the [research plan](research.md) for evidence gates.
