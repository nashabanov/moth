# CLI tunnel design

## Context

[Darwin TUN research](../../../../docs/research.md) found that Xray 26.11.9 accepts a TUN configuration and has a Darwin path for an inherited tunnel descriptor. In that path the caller configures the interface and routes. The configuration check did not open an interface. Apple recommends Network Extension for production VPNs. Each raw-TUN combination therefore needs independent runtime evidence.

## Goals and scope

Provide a terminal-only full tunnel for an explicitly selected, pinned Moth profile. Keep ordinary proxy commands usable without elevated privileges or helper installation. A native VPN entry, a graphical host and persistent blocking after disconnect are outside this change.

## Decisions

### Installation and updates

All three distribution channels supply compatible CLI and helper builds. Package installation runs as the user. Explicit setup requests administrator approval, installs a root-owned helper and launchd definition in protected system locations, and records the enrolling user. The service must never execute a binary from a user-writable Homebrew prefix, Cargo bin directory or extracted archive. Repeated setup reconciles the same installation. Stage and verify replacements before activation, reject incompatible versions with setup guidance, and leave a recoverable installation on denial or interrupted upgrade. Upgrade or uninstall drains an active generation before replacing or removing its owner.

The two-step macOS build embeds the package helper SHA-256 in the CLI. The user CLI opens the package image once. The privileged system interpreter copies that open image to a private root directory, verifies the protected bytes against the build pin and then invokes the protected installer. The launchd plist selects one of two protected executable slots. A durable copy of the previous plist allows the next authorized setup or uninstall to reconcile an interrupted upgrade.

Homebrew ships a formula and resolves a qualified external Xray version. GitHub Releases supplies architecture-labelled archives with checksums and CLI/helper installation instructions. Cargo builds both executables from a tagged checkout with the lockfile. Document the external Xray prerequisite for archives and source builds. Ordinary package removal can leave system files behind, so document explicit tunnel uninstall before removing the CLI in every channel.

### Authority and session ownership

The workspace builds the privileged executable in the independent moth-tunnel-helper package. Its macOS backend owns Darwin operations. A future OS can supply its own backend and peer authentication under the same executable boundary. The daemon communicates over IPC and carries no dependency on the helper package.

The helper authenticates the local peer using OS credentials and authorizes the enrolled user. Its narrow protocol admits one generation, derives allowed operations from its owned interface and session, and rejects arbitrary commands, executable paths, file writes and unrelated route mutations. It owns interface creation, address and MTU configuration, scoped DNS, routes and their cleanup. It hands a descriptor only to the authenticated session owner. Profile secrets and engine configuration stay on the user side.

The ordinary-user daemon resolves the pinned revision, performs VPN-specific preflight, and launches and reaps ordinary-user Xray with the inherited descriptor. Close all unused descriptor copies. Retain strict proxy input validation. Reject conflicting proxy or tunnel sessions without altering the serving generation. Use pure typed lifecycle transitions and explicit OS, clock and IPC boundaries consistent with ADR 0005.

### Routing and recovery

Activation has three observable milestones. First, the helper binds an authenticated daemon connection to a generation and hands off a single interface FD. A restarted daemon can reuse a numeric generation, so bind messages to the admitted session incarnation as well. Second, once the daemon has launched the pinned engine and verified its outer path, the helper accepts a generation-scoped commit of the prepared routes and resolver. Third, the daemon publishes readiness after independent post-commit probes. A cancellation or owner loss during any milestone invalidates later completions. Preserve ownership until all partial effects are reconciled.

During startup the daemon delegates packet-process ownership to a dedicated ordinary-user worker over a private lifetime socket. Loss of the daemon closes the socket and the worker drains Xray before releasing the helper lease. A random journal generation and authenticated connection fence the descriptor transfer and release. A restarted helper compares the outstanding interface with the kernel inventory before admitting another generation. The CLI negotiates the tunnel protocol before transmitting pinned input to the daemon.

The existing core Generation and ProfileRef types identify local lifecycle events and the pinned input. Keep raw descriptors in the OS adapters. The Xray adapter already clears the command environment and runs version and config checks as separate children. Supply XRAY_TUN_FD and an explicit child descriptor mapping only to the packet process. Keep the parent copy close-on-exec and close it after the handoff to the engine or a failed spawn. Reap the engine before declaring its descriptor ownership released.

Xray 26.11.9 duplicates an inherited FD and skips native interface setup, automatic system routes and its Darwin route monitor on this path. Outbound interface binding is a separate socket operation. Qualify the physical interface selection across gateway changes. Darwin also needs a Moth-owned resolver effect. [Darwin TUN](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go) and [system DNS build constraints](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_system_dns.go).

XrayTun supplies a precedent for deferred route commit and recovery from recorded mutations. Record intent before each route or resolver mutation, compare the live value with the installed value during recovery, and retain unresolved ownership after a failed release. V2RayXS's subprocess fixes motivate testing unrelated children for leaked descriptors. Waypoint places engine launch in its helper and drops credentials before exec. Moth keeps engine ownership with the user daemon. [XrayTun supervisor](https://github.com/harodggg/xrayTun/blob/985c193343e47e4f50d0f1cf3aa45cab6498721f/apps/desktop/src/supervisor.rs), [V2RayXS launcher fix](https://github.com/tzmax/V2RayXS/commit/3b13c9403f46ba3325f323635d059b103fad26d2) and [Waypoint helper](https://github.com/mrvasil/Waypoint/blob/03e3ef68296f4a6fffba5241df0c030cde0199ea/Sources/WaypointVPNHelper/main.c).

A named profile may set `tunnel_dns` to an IPv4 or IPv6 resolver address. The default is Cloudflare’s public resolver at `1.1.1.1`. Pin the effective address with the profile revision and pass it to the tunnel worker. Proxy mode continues to use its existing resolution path.

The helper attaches both half-default routes in each family to the leased utun and checks for more-specific unscoped paths. It refuses to displace an existing physical host route. The engine's outer socket uses its physical interface scope. Ordinary applications reach the peer address through the utun. The helper publishes temporary IPv4, IPv6 and DNS service entries for this generation and requests primary service rank. The worker waits for the default system resolver to request both A and AAAA records, verifies HTTPS separately over each family and checks physical carrier, gateway and route ownership while connected. The [qualification record](../../../../crates/moth-tunnel-helper/tests/macos/RIG.md#full-tunnel-commit-and-independent-forwarding) gives the measured OS and engine combination.

Resolve and establish the engine's outer path before diverting both address families and system DNS. Demonstrate that unrelated application traffic cannot use the outer path as a bypass, including traffic to the peer's address. Publish readiness only after the engine, both address families, resolver and forwarding checks succeed. On engine exit or underlay change invalidate readiness immediately. Re-establish a verified path within a bounded recovery deadline or drain the generation.

Give acquisition, cancellation, recovery and release explicit deadlines. Fence late replies by generation. Record sufficient ownership before mutation to reconcile partial setup, daemon/helper restart and client loss. An accepted session survives CLI exit. Restore only state still owned by the generation, preserve newer third-party changes, and retain outstanding releases for bounded retry. Report uncertainty and the next safe action without exposing paths, credentials or raw engine output.

## Qualification and release

On a recoverable Mac, start with one fixture host route and a controlled echo peer. Prove descriptor transfer, ordinary-user packet delivery, denial handling and restoration after forced interruption. Proceed to dual-stack full-tunnel trials only after that passes. Record versions, environment, triggers, deadlines, independent observations and cleanup under the [platform acceptance contract](../../../specs/macos-platform-acceptance/spec.md). A failed or deferred trial leaves the affected combination unverified.
