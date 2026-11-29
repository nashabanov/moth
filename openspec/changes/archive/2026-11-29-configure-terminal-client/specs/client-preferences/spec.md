# Terminal client TOML preferences

## Purpose

Display fields and keys are fixed. The client has no settings file that supplies a default share link for startup. Load a user TOML file for session fields, keyboard bindings and a default launch URI. Support an explicit settings path and retain explicit CLI input precedence.

## ADDED Requirements

### Requirement: Terminal client TOML preferences

The client SHALL read optional session fields, action bindings and a default share link from TOML, validate them before executing an action and use explicit launch inputs in preference to the default link.

#### Scenario: Configured startup

- **WHEN** bare up reads valid connection.link
- **THEN** start the validated link without creating a catalog entry, while explicit --profile or --config selects that input instead.

#### Scenario: Customized session

- **WHEN** session.fields selects traffic and protocol and keys.stop is remapped
- **THEN** the panel shows the selected details, mandatory status and errors, and the key legend and stop action use the same effective binding.

#### Scenario: Invalid settings

- **WHEN** a key collides, a field is unknown, a settings path is explicitly missing or a secret-bearing file is accessible to others
- **THEN** report a sanitized settings error before submitting a lifecycle action.
