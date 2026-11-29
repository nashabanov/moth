## ADDED Requirements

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
