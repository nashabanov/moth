# Design

## Context

The README records 28 forwarding cases on Xray 26.11.9. The URI importer in `moth-profiles/src/share_link.rs` decodes a bounded link and generates JSON. The independent schema in `moth-xray/src/config.rs` admits generated and file-backed configurations. A parser-only change can therefore save a syntactically correct option that the engine adapter rejects.

## Goals / Non-Goals

Support portable client connection settings through the named profile editor and equivalent local JSON. Subscription retrieval, server configuration, system routing and UDP service on the local SOCKS listener are outside this change. mKCP uses UDP between engine peers and can still carry a TCP request from that listener.

## Decisions

1. Define “popular” by observable interoperability. Inventory the upstream URI convention plus the read/write mappings in libXray and v2rayN for each scheme. Pin revisions, trace delegated helpers and distinguish exporter output from historical reader aliases. Give every observed field a disposition, including fields absent from the initial extension table. Record a synthetic example per distinct encoding. This gives reviewers a reproducible coverage criterion without relying on guessed market share. [VLESS URI convention](https://github.com/XTLS/Xray-core/discussions/716), [libXray share converters](https://github.com/XTLS/libXray/tree/6e33510350d18a9b906495ff81ae9eb572144ddd/share), [v2rayN format handlers](https://github.com/2dust/v2rayN/tree/b8611c4ae9fcd2750d04642268624b0c1e079aea/v2rayN/ServiceLib/Handler/Fmt).
2. Keep decoding and exporter aliases in moth-profiles. Decode each URI component once, resolve aliases in protocol and transport context, and reject duplicate canonical fields before constructing the outbound. Preserve omitted values separately from explicit empty values where Xray assigns different semantics. Maintain existing defaults, including Trojan TLS and raw transport.
3. Extend the typed settings and validation in moth-xray. For inline XHTTP and FinalMask objects enumerate accepted members, types and bounds recursively, including split download settings. Enforce the existing URI and JSON size limits, reject duplicate JSON members before deserialization loses them, and reject file or resolver references that break the self-contained contract. Accepting opaque JSON would let nested fields bypass validation. Handle a Trojan password as an opaque credential even when it resembles a VLESS ID.
4. Use engine preflight to detect unsupported syntax and a peer to establish behavior. For example, require a round trip with matching REALITY verification material and failure with mismatched material. For early data, inspect the actual handshake or require the peer to receive the configured header. Track the source spelling, expected outbound, positive observation and negative control for each option. Reuse the existing peer runner and its cleanup paths.

## Risks / Trade-offs

- Exporters can interpret a path query such as `ed` differently. Cover literal and encoded paths with regression fixtures. Admit an alias only when decoding it preserves existing semantics.
- Some upstream modes or legacy encodings may have been removed or silently ignored by the pinned engine. Record the exact revision, failing stage and sanitized observation. A trial lacking a suitable peer remains unverified with its prerequisites and pass criteria recorded.
- Explicit plaintext can expose Trojan credentials on the path to the server. Label that property in the matrix and require an explicit security selection. Verification failures must never trigger a plaintext retry.

## Migration Plan

Existing revisions retain their pinned bytes. Exercise reopening, saving and activating old profiles before advertising the expansion. Publish each verified row with its reproduction command. Users returning to an older binary may need to select a profile using the previous matrix.
