# connection-profiles Specification

## Purpose

Let a terminal user retain reproducible local connection inputs and move a running session to a chosen server.

## Requirements

### Requirement: Durable private profile catalog
Moth SHALL assign opaque persistent IDs to imported profiles, retain validated connection inputs across restarts, and list only safe metadata. Catalog edits SHALL publish atomically and preserve the immutable input of a running generation.

#### Scenario: Source file goes away
- **WHEN** a user imports supported self-contained JSON and later removes the source file
- **THEN** a fresh CLI can list the profile and start it by ID using the saved bytes and recorded execution context.

#### Scenario: Remove active entry
- **WHEN** the active profile is removed from the catalog
- **THEN** the session continues until an explicit lifecycle command and a later lookup of the removed ID fails.

### Requirement: Checked VLESS import
Moth SHALL parse the supported VLESS URI fields, generate a self-contained Xray configuration with one loopback SOCKS inbound and reject unsupported transport combinations or ambiguous parameters before persisting a profile.

#### Scenario: Supported link
- **WHEN** a user supplies a supported link via standard input
- **THEN** import returns a profile ID and subsequent activation passes the generated configuration through checked Xray startup.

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

### Requirement: Interactive profile selection and removal

The CLI SHALL provide a terminal list for start, switch and removal. CLI and dashboard SHALL support confirmed interactive deletion of manual catalog entries while preserving active session ownership.

#### Scenario: Pick a duplicate label

- **WHEN** the operator selects one of two equally named entries for switch
- **THEN** show the source and ID to disambiguate and submit only the chosen ID through the existing switch path.

#### Scenario: Remove or cancel

- **WHEN** a user requests interactive deletion from the CLI or dashboard
- **THEN** cancel keeps the entry and confirmation removes exactly the chosen manual ID, leaving a running generation intact.

#### Scenario: Managed or stale selection

- **WHEN** the row belongs to a subscription or another client removed it
- **THEN** identify its owner or report it missing, refresh the view and leave other rows intact.

#### Scenario: Noninteractive caller

- **WHEN** a script requests --pick without a terminal or supplies an explicit removal ID
- **THEN** the picker fails promptly with usage guidance and direct-ID removal retains its existing behavior.
