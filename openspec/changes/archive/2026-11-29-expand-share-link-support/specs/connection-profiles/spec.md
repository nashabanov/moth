# VLESS and Trojan share-link compatibility

## ADDED Requirements

### Requirement: VLESS and Trojan share-link compatibility

Moth SHALL accept VLESS and Trojan URIs in the supported matrix, preserve the meaning of recognized fields and reject ambiguous or unsupported settings before catalog mutation.

#### Scenario: Transport mapping

- **WHEN** a supported TLS link specifies WS or HTTPUpgrade host and path, gRPC serviceName, or XHTTP host, path and mode
- **THEN** the generated outbound retains the selected transport and its exact decoded settings.

#### Scenario: Credential forms

- **WHEN** a Trojan URI contains a percent-encoded password or a VLESS URI contains a UUID
- **THEN** the engine receives the correct credential and the command returns only a profile ID.

#### Scenario: Invalid combination

- **WHEN** a URI has conflicting aliases, a VLESS-only flow on Trojan or an unlisted setting
- **THEN** return a sanitized failure without publishing a partial profile.

### Requirement: Versioned import matrix

Moth SHALL implement the following URI matrix for the supported engine baseline. Each advertised combination requires a successful checked launch and loopback forwarding fixture.

#### Scenario: Transport compatibility

- **WHEN** a syntactically valid share link uses a combination listed below
- **THEN** import preserves its protocol, transport, security and applicable settings.

| Transport | VLESS | Trojan | URI settings in scope |
| --- | --- | --- | --- |
| tcp / raw | TLS, REALITY | TLS, REALITY | headerType=none |
| ws | TLS | TLS | host, path |
| httpupgrade | TLS | TLS | host, path |
| grpc | TLS | TLS | serviceName, authority |
| xhttp | TLS, REALITY | TLS, REALITY | host, path, mode=auto/packet-up/stream-up/stream-one |

TLS rows include sni, fp, alpn and pcs. REALITY rows include sni, fp, pbk, sid and spx. VLESS accepts encryption=none and optional Vision flow on raw TLS/REALITY. Trojan defaults to TLS when security is omitted. TLS verification stays enabled. Check each combination against a compatible peer before marking it supported. Document engine rejection separately from unknown query keys.

#### Scenario: Previously supported profile

- **WHEN** an existing raw REALITY or packet-up TLS VLESS link is imported again during subscription refresh
- **THEN** the resulting connection retains its prior identity and remains usable.
