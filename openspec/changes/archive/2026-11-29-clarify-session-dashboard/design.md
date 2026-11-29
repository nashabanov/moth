# Session activity and identity

## Context

macOS nettop supplies process socket counts at roughly one-second intervals, including loopback and overhead. Use the daemon generation and captured input for identity. A selected row or a profile name cannot establish protocol.

## Goals / Non-Goals

Show a color-and-text session status, outbound protocol, transport, security, input origin, local inbound and sanitized errors. Keep the active session visible when the highlighted profile changes.

## Decisions

Compare adjacent complete, continuous samples from the same ready generation during a three-second window. Both directional deltas positive gives green Active. Label one-way traffic amber Sending or Receiving, zero amber Idle, stale/missing evidence gray Activity unknown. Render disconnected gray, transitions amber and lifecycle/cleanup failures red first. Keep last endpoint check failure visible with its age. Distinguish inbound SOCKS/HTTP, outbound VLESS/Trojan and transport/security from source kind (JSON, manual share link, subscription).

## Risks / Trade-offs

Legacy profiles can lack provenance. Decode only verified protocol metadata and render unknown fields explicitly. Add optional safe snapshot fields with compatibility tests and pin metadata before catalog edits. Keep secrets, peers and destinations off screen.
