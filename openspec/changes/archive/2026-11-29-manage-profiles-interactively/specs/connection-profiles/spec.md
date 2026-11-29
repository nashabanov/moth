# Interactive profile selection and removal

## ADDED Requirements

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
