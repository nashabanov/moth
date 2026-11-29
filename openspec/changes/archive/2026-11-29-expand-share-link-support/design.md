# VLESS and Trojan share-link compatibility

## Context

Use the repository engine baseline Xray 26.11.9. Track VLESS URI semantics against [XTLS discussion 716](https://github.com/XTLS/Xray-core/discussions/716) and Trojan conventions against [XTLS/libXray](https://github.com/XTLS/libXray). These are import targets awaiting fixture verification.

## Goals / Non-Goals

Publish a versioned compatibility matrix and use one decoder for standalone imports and subscription members. Cover both credential forms, transport settings and explicit rejection of unsupported combinations.

## Decisions

Parse the scheme and authority first (VLESS UUID or percent-decoded Trojan password). Normalize aliases before duplicate detection. Generate a single loopback SOCKS inbound and pass the result through moth-xray validation. Share the normalized configuration with subscription identity hashing. Keep existing saved bytes and stable IDs for previously accepted links.

### Target matrix for Xray 26.11.9

| Transport | VLESS | Trojan | URI settings in scope |
| --- | --- | --- | --- |
| tcp / raw | TLS, REALITY | TLS, REALITY | headerType=none |
| ws | TLS | TLS | host, path |
| httpupgrade | TLS | TLS | host, path |
| grpc | TLS | TLS | serviceName, authority |
| xhttp | TLS, REALITY | TLS, REALITY | host, path, mode=auto/packet-up/stream-up/stream-one |

TLS rows include sni, fp, alpn and pcs. REALITY rows include sni, fp, pbk, sid and spx. VLESS accepts encryption=none and optional Vision flow on raw TLS/REALITY. Trojan defaults to TLS when security is omitted. TLS verification stays enabled. Check each combination against a compatible peer before marking it supported. Document engine rejection separately from unknown query keys.

## Risks / Trade-offs

Engine support and URI conventions evolve independently. Record reference revisions, engine version and positive/negative fixtures per row. Record explicit unsupported rows for the remaining upstream fields, including nested XHTTP extra, FinalMask and external resources.
