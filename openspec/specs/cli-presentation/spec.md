# cli-presentation Specification

## Purpose

Status prints Rust debug values and raw timestamps. Profile and subscription lists are difficult to scan interactively. Give lifecycle commands a short outcome line, group observation details, and align list columns on terminals. Preserve machine-readable forms and script-visible exit behavior.

## Requirements

### Requirement: Readable command output

Human-facing CLI output SHALL label lifecycle state, readiness, observation age, traffic units and actionable failures where applicable, and preserve existing JSON, ID output, streams and exit codes.

#### Scenario: Interactive status

- **WHEN** a terminal user requests status for a failed generation with outstanding cleanup
- **THEN** the first line identifies the failed session and subsequent lines identify the failure and next cleanup action in plain language.

#### Scenario: Pipeline

- **WHEN** a script captures an import ID, redirects a list or requests a JSON snapshot
- **THEN** stdout contains the existing machine-readable representation without decoration and diagnostics retain their existing stream.

#### Scenario: Narrow terminal

- **WHEN** a list is displayed in a 40-column terminal with color disabled
- **THEN** each record remains distinguishable by label and complete ID with no ANSI escapes.
