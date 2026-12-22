# connection-profiles Specification

## Purpose

Define how named profiles are validated, saved and selected. A saved revision pins the input for [startup](../connection-lifecycle/spec.md) and [verification](../profile-latency/spec.md).

## Requirements

### Requirement: Durable private profile catalog

Moth SHALL publish valid named profiles as one private editor transaction. Each profile supplies one compatible URL or one reference to supported local Xray JSON. The accepted revision pins validated bytes and execution context. A failed or conflicting save SHALL preserve the last accepted snapshot.

#### Scenario: Source file goes away

- **WHEN** accepted JSON later disappears
- **THEN** the saved revision remains usable and the next edit reports any unresolved reference before publication.

#### Scenario: Remove active entry

- **WHEN** the user changes, renames or deletes the active entry
- **THEN** the captured name, input, endpoint and ownership of the running session persist until explicit activation or down.

#### Scenario: First edit

- **WHEN** the user opens edit with no prior configuration
- **THEN** open a minimal commented TOML template in VISUAL or EDITOR, and allow adding, renaming, changing and deleting named tables without exposing internal metadata.

#### Scenario: Reject the complete edit

- **WHEN** a duplicate name, unsupported link, invalid reference, insecure file, editor failure or concurrent publication prevents a save
- **THEN** identify the cause and corrective action without secret values, publish no part of the edit and keep status, down and logs usable even with malformed local configuration.

### Requirement: Checked VLESS import

Moth SHALL parse the supported VLESS URI fields, generate a self-contained Xray configuration with one loopback SOCKS inbound and reject unsupported transport combinations or ambiguous parameters before persisting a profile.

#### Scenario: Supported VLESS link

- **WHEN** a user saves a supported link through the editor
- **THEN** the profile becomes selectable by name and subsequent activation passes the generated configuration through checked Xray startup.

#### Scenario: Ambiguous input

- **WHEN** a link contains duplicate security parameters or unsupported transport settings
- **THEN** import returns a sanitized failure, preserves the catalog and omits the link and credentials from output.

### Requirement: Explicit serialized switch

The daemon SHALL serialize switching against lifecycle mutations, pin the target revision and preflight it before stopping the current session. It SHALL wait for confirmed release before launching the candidate and report success only after verified local readiness.

#### Scenario: Target fails preflight

- **WHEN** the target is missing or fails config or engine preflight
- **THEN** the switch fails and the current ready generation continues.

#### Scenario: Target fails after the old session stops

- **WHEN** the old session is fully released but the target fails to become ready
- **THEN** status reports the target generation's actual failure and outstanding cleanup. A new start or switch requires an explicit command.

#### Scenario: Stop races a switch

- **WHEN** down is accepted while the switch is pending
- **THEN** the switch is cancelled, the daemon settles any accepted acquisitions and a delayed completion cannot start the target after down succeeds.

### Requirement: VLESS and Trojan share-link compatibility

Moth SHALL accept VLESS and Trojan URIs in the supported matrix, preserve the meaning of recognized fields and reject ambiguous or unsupported settings before catalog mutation.

#### Scenario: Transport mapping

- **WHEN** a supported TLS link specifies WS or HTTPUpgrade host and path, gRPC serviceName, or XHTTP host, path and mode
- **THEN** the generated outbound retains the selected transport and its exact decoded settings.

#### Scenario: Credential forms

- **WHEN** a Trojan URI contains a percent-encoded password or a VLESS URI contains a UUID
- **THEN** the engine receives the correct credential and saving reports success without echoing the link.

#### Scenario: Invalid combination

- **WHEN** a URI has conflicting aliases, a VLESS-only flow on Trojan or an unlisted setting
- **THEN** return a sanitized failure without publishing a partial profile.

### Requirement: Versioned import matrix

Moth SHALL implement the following URI matrix for Xray 26.11.9. The [compatibility inventory](../../../docs/share-link-matrix.md) records field mappings and exclusions. Each advertised combination requires a successful checked launch and loopback forwarding fixture.

#### Scenario: Transport compatibility

- **WHEN** a syntactically valid share link uses a combination listed below
- **THEN** import preserves its protocol, transport, security and applicable settings.

| Transport | Security for VLESS and Trojan | URI settings in scope |
| --- | --- | --- |
| tcp / raw | TLS, REALITY, none | Default headerType=none or HTTP header with host and path lists |
| ws / websocket | TLS, none | host, path and early data |
| httpupgrade | TLS, none | host and path |
| grpc / gun | TLS, REALITY, none | serviceName, authority and mode=gun/multi |
| xhttp / splithttp | TLS, REALITY, none | host, path, mode=auto/packet-up/stream-up/stream-one and inline extra |
| kcp / mkcp | TLS, none | mtu and tti |

TLS rows include sni, fp, alpn and pcs. REALITY rows include sni, fp, pbk, sid and spx. VLESS accepts encryption=none and optional Vision flow on raw TLS/REALITY. Trojan defaults to TLS when security is omitted. TLS verification stays enabled. Check each combination against a compatible peer before marking it supported. Document engine rejection separately from unknown query keys.

#### Scenario: Preserve raw REALITY and packet-up TLS settings

- **WHEN** an existing raw REALITY or packet-up TLS VLESS link is saved in the editor
- **THEN** the generated outbound retains the selected transport and security mode, and a request reaches the controlled origin through the matching peer.

#### Scenario: Import a client-exported option

- **WHEN** a user saves a link containing an applicable option from the extension table below
- **THEN** Moth SHALL preserve the decoded setting, protocol defaults and peer identity in the generated outbound, and admit equivalent self-contained local JSON through the same engine validation.
- **AND** each row SHALL identify the applicable protocol, wire spelling, aliases, default, allowed values and engine revision in the published matrix.

| Extension family | Target settings and applicability |
| --- | --- |
| VLESS identity and encryption | Xray-compatible custom user IDs and client-side VLESS Encryption strings alongside UUID and `none`. Reject these fields on Trojan. |
| gRPC | Cover `gun` and `multi`, service name and authority. The pinned engine has no `guna` codec selection. An omitted or empty `serviceName` selects the default gRPC service. |
| WebSocket | Cover exporter forms for early-data length and header, including encoded path conventions where equivalent. Preserve literal path queries on existing links. |
| XHTTP | Cover inline `extra` for headers, padding ranges, upload size/interval, multiplexing and split download settings. Validate each nested key and endpoint. |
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

### Requirement: Confirm a named profile

CLI and TUI SHALL allow keyboard navigation, search and explicit confirmation by unique saved name. Highlight and active identity SHALL have distinct indicators. Removal SHALL occur only through the editor.

#### Scenario: Select or cancel

- **WHEN** a user filters, highlights, then cancels
- **THEN** no activation or verification is submitted.

#### Scenario: Switch from the selector

- **WHEN** office is ready, the user opens unnamed up, navigates to home and presses Enter
- **THEN** the daemon keeps office serving until home passes preflight, confirms release before replacement and returns the verified home endpoint. Cancelling before Enter keeps office serving.

#### Scenario: Confirm a changed selection

- **WHEN** another client changes or removes the highlighted revision before confirmation
- **THEN** refresh the list and require a fresh selection.

### Requirement: Named activation

The daemon SHALL resolve an admitted pinned activation against current state, joining equivalent starts, reusing the identical ready profile revision and serializing a switch for a different ready target.

#### Scenario: Explicit reconnect

- **WHEN** the saved active profile changed and the user explicitly submits up by name or confirms Enter
- **THEN** preflight its new revision and switch using the usual cleanup contract. A repeat against the ready unchanged revision starts no child.

### Requirement: Review legacy data

Migration SHALL preserve original catalog and preference files and publish only on explicit editor save.

#### Scenario: Legacy catalog contains duplicate names and managed entries

- **WHEN** edit prepares the first named configuration
- **THEN** it offers distinct names for stored manual and managed inputs, identifies managed entries as static copies, excludes source URLs, and leaves legacy data recoverable after success, failure or interruption.

### Requirement: Locate and correct rejected profile inputs

A rejected edit SHALL identify the affected document and include its one-based line when known. For a recognized setting it SHALL name the field, explain the violated constraint and describe a valid edit. It SHALL report independent violations together within a share link when they can be determined reliably. A failed edit SHALL preserve the last accepted revision.

#### Scenario: Conflicting profile sources

- **WHEN** a profile table supplies both url and file
- **THEN** the diagnostic locates the affected table or fields and tells the user to keep exactly one of url and file.

#### Scenario: Malformed profiles document

- **WHEN** a profiles TOML table header lacks its closing bracket and the parser locates the syntax error
- **THEN** the diagnostic identifies the profiles document and the reported line and tells the user to close the table header with a bracket.

#### Scenario: Independent link errors

- **WHEN** a VLESS or Trojan link contains multiple independently identifiable parameter violations
- **THEN** one rejection identifies the url line and gives the applicable rule or supported edit for each offending recognized parameter, without printing the link.

#### Scenario: Invalid referenced JSON

- **WHEN** a readable private file contains malformed JSON with a known syntax location
- **THEN** the diagnostic identifies the file field in the profiles document, distinguishes the line in the referenced JSON and explains how to correct the syntax when known.

#### Scenario: Unsupported Xray setting

- **WHEN** the referenced JSON parses but a recognized inbound setting violates a supported configuration rule
- **THEN** the diagnostic locates the file field, identifies the affected JSON setting and states the supported constraint.

#### Scenario: File cannot be opened

- **WHEN** the referenced file is confirmed missing
- **THEN** the diagnostic locates the file field and tells the user to restore the file or update the reference.
