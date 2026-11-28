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
