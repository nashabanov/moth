## ADDED Requirements

### Requirement: Diagnose one pinned profile

Moth SHALL expose a single public diagnostics command, `moth diagnose [PROFILE]`, with target selection, explicit optional service inputs, JSON and bundle export. Interactive selection SHALL confirm a current revision without activation. Named runs SHALL support redirected streams. JSON mode SHALL require a name and never prompt, enter terminal mode or emit ANSI codes.

#### Scenario: Network failure reported to an agent

- **WHEN** a named JSON snapshot completes with a broken proxy
- **THEN** emit exactly one schema-versioned report on stdout and exit 0. Connection status describes the tested path. Sanitized progress and operational errors belong on stderr.

#### Scenario: Interrupt, deadline or internal fault

- **WHEN** a controlled interrupt, deadline or internal error ends an admitted snapshot
- **THEN** emit the available report with cancelled, partial or internal-error status respectively. Exit 130 on interrupt and 1 on deadline or operational failure. A requested export failure also exits 1 and preserves the report on JSON stdout.

#### Scenario: Invocation before admission

- **WHEN** the profile is omitted without a usable interactive terminal or with JSON, or an option is invalid
- **THEN** exit 2 with sanitized usage on stderr before selecting or starting. Unknown named profile exits 1. Cancellation before confirmation exits 130.
