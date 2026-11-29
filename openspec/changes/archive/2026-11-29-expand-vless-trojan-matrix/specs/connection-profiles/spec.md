## MODIFIED Requirements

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

- **WHEN** an existing raw REALITY or packet-up TLS VLESS link is saved in the editor
- **THEN** the resulting connection preserves its connection semantics and remains usable.

#### Scenario: Import a client-exported option

- **WHEN** a user saves a link containing an applicable option from the extension table below
- **THEN** Moth SHALL preserve the decoded setting, protocol defaults and peer identity in the generated outbound, and admit equivalent self-contained local JSON through the same engine validation.
- **AND** each row SHALL identify the applicable protocol, wire spelling, aliases, default, allowed values and engine revision in the published matrix.

| Extension family | Target settings and applicability |
| --- | --- |
| VLESS identity and encryption | Xray-compatible custom user IDs and client-side VLESS Encryption strings alongside UUID and `none`. Reject these fields on Trojan. |
| gRPC | Both protocols with TLS or REALITY. Cover explicit `gun`, `multi`, upstream `guna`, service name and authority wherever the pinned engine implements the requested mode. An omitted or empty `serviceName` selects the default gRPC service. |
| WebSocket | Both protocols over TLS. Cover exporter forms for early-data length and header, including encoded path conventions where equivalent. Preserve literal path queries on existing links. |
| XHTTP | Both protocols across existing modes and security rows. Cover inline `extra` for headers, padding ranges, upload size/interval, multiplexing and split download settings. Validate each nested key and endpoint. |
| TLS and REALITY | Both protocols on compatible transports. Cover additional engine fingerprints, explicit ALPN lists, TLS `vcn`, inline `ech` and REALITY `pqv`. Maintain certificate and peer verification. |
| Additional transports and security | Cover explicit `security=none` on compatible transports, raw HTTP headers, mKCP `mtu` and `tti`, and applicable inline FinalMask `fm` settings. Record legacy KCP seed/header encodings separately. Preserve Trojan's default TLS and the requirement for explicit VLESS security. |

For each extension Moth SHALL support the combinations exported by the reference clients that the pinned engine can forward within Moth's single-outbound, self-contained profile contract. A row with an engine limitation, an external-resource dependency or an outstanding peer trial SHALL state the specific reason and remain excluded from the advertised supported set. A plaintext link must request that security mode explicitly.

#### Scenario: A recognized setting cannot be honored

- **WHEN** a link requests an unavailable mode, a conflicting alias, a verification bypass or an unknown field inside an otherwise recognized option
- **THEN** Moth SHALL reject the whole edit with a sanitized field or setting-family diagnostic and preserve the last accepted revision.

#### Scenario: Publish compatibility evidence

- **WHEN** a combination is documented as supported
- **THEN** a synthetic fixture SHALL import the profile, pass checked startup, deliver a request through its SOCKS inbound to an independent loopback origin and verify resource release.
- **AND** each advertised option SHALL have a decoded-config assertion and a peer observation or negative control where the option changes authentication, negotiation or routing.

#### Scenario: Report an active mKCP session

- **WHEN** a current CLI reads status for a verified mKCP session
- **THEN** the session identity reports transport `kcp`. Users SHALL upgrade the CLI and daemon together before activating mKCP because a previous client can reject this transport value.
