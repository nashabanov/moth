# Design

## Context

Moth supervises a system-installed Xray process under ADR 0002. Its profile importer accepts a loopback TCP proxy and rejects UDP and custom routing. The raw Darwin TUN research verified configuration parsing only. A system proxy preference would still leave applications that open their own sockets outside Moth.

## Goals / Non-Goals

Use a signed macOS host for one-time enrollment and a packet tunnel provider for subsequent starts from System Settings. Keep enrollment opt-in. Per-app routing, a separate HTTP proxy preference, and always-on enforcement after disconnect are outside this change.

## Decisions

- Persist a stable provider configuration identifier and an opaque reference to a pinned profile. The host owns enrollment and reconciles repeated setup against its own identifier. Resolve secrets under the user's authority at activation and return an actionable error if the revision disappeared.
- Prototype a provider reading and writing packets through the public packet-flow API. Translate IP flows into TCP and UDP exchanges with a VPN-specific, access-controlled engine endpoint. Have the ordinary-user daemon validate and supervise Xray. Derive its runtime input from a validated outbound and verify VPN transport support separately from ordinary proxy import. Avoid dependence on a private tunnel descriptor. Prove provider-to-daemon authentication, endpoint isolation and engine bootstrap from a cold System Settings start before adopting the bridge or adding a dependency.
- The provider applies both address families' full-tunnel settings and a tunnel-scoped default resolver. Prove that the engine can open its outer transport without recursion or a destination-wide bypass for other applications. Record endpoint resolution and any mandatory OS exceptions on each qualified build. An unbounded exclusion or a missing family fails qualification.
- Bind each activation to a generation. The provider owns network settings and flow translation. The daemon owns the engine and its endpoints. Reject conflicting daemon sessions without disturbing their owner. Serialize cancellation and late acquisitions, invalidate readiness on loss, and retry only outstanding releases. Apply explicit startup, recovery and cleanup deadlines at the effect boundaries. Keep OS handles in adapters and lifecycle events in moth-core, consistent with ADR 0005.

## Risks / Trade-offs

A signed provider might be unable to isolate its outer path or reach the external engine using public interfaces. Require demonstrated TCP, UDP and DNS delivery plus negative underlay observations before product integration. If the prototype fails, record the limitation and revisit the architecture through review. Embedding Xray would require revisiting ADR 0002.

## Migration Plan

Ship the signed components only for qualified combinations. Existing proxy users opt in by selecting a saved profile and approving enrollment. To roll back, disconnect, remove the owned configuration, confirm route and DNS restoration, then remove the provider package.
