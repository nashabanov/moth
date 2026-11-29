# Moth product baseline

## Vision and problem

Developers who already use Xray need to know whether a connection is usable, what failed and who owns cleanup. Starting a binary by hand leaves each terminal script to infer readiness and coordinate shutdown. Moth gives terminal users one local authority over that lifecycle.

## Audience and core use cases

A developer starts a known configuration and checks whether a tool can use its local proxy. A script reads machine-readable status and reports a failure. A daily user closes the interface, later opens another client and switches profiles through the same daemon.

## Accepted principles and boundaries

macOS first, terminal first, reliability first and local first. Favor native platform behavior and a small command surface. The daemon is the product. The interfaces are just clients.

Rust with Tokio owns the control plane. The official external Xray-core process handles network traffic. The CLI (Clap) and TUI (Ratatui and Crossterm) reach the independent daemon through a Unix domain socket. App configuration uses TOML and Xray consumes JSON. Use mise for development and prefer Homebrew for distribution. See the [accepted decisions](adr/).

## First public release

| User workflow | Release contract |
| --- | --- |
| Manage profiles | Edit named TOML tables in an external editor. Validate the whole change, retain the last valid inputs and preserve the running session. |
| Use a proxy | Open the list with bare moth. Select and confirm a saved name, connect or switch with up, see the verified local endpoint and disconnect with down. Status and status --json remain available independently. |
| Verify a profile | Explicit ping performs a bounded TLS-verified request through the selected revision, including an isolated check while another connection stays ready. Show timing and age. |
| Understand a failure | Read private bounded attempt logs in CLI or TUI after startup failure or shutdown. Provide a safe next action. |

The first release excludes subscription management, unsaved defaults, configurable dashboards and keys, traffic analysis, direct TCP/ICMP ping modes, automatic monitoring and latency-based selection. Preserve legacy data during migration. The [research plan](research.md) tracks separate macOS experiments for TUN, system routing and crash restoration.

## Non-goals

Developing protocols, forking Xray, embedding Go through FFI and designing a generic engine framework are outside the architecture. The MVP excludes privileged networking, automatic failover, managed engine downloads and GUI work.

## Assumptions, risks and open questions

One trusted, self-contained profile provides a single loopback SOCKS5 or HTTP listener. A verified local listener can remain ready when the remote path fails. A profile check therefore needs independent HTTPS delivery evidence. Process attribution, orphan handling, engine CLI drift and connectivity to the chosen verification origin affect the claims the client can make.

Release evidence must identify the macOS and Xray versions actually tested. Safe orphan reconciliation and privileged networking remain evidence-gated. The distribution license remains an owner decision. See the [research plan](research.md).
