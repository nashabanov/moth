# connection-logs Specification

## Purpose

Define the private, bounded history of connection and verification attempts that remains readable after shutdown. [Session observations](../session-observations/spec.md) covers live progress and result age.

## Requirements

### Requirement: Inspect attempt history

Moth SHALL record bounded, timestamped events grouped by attempt and captured profile name, with validation, preflight, startup, listener readiness, explicitly requested verification, failure, stop and cleanup outcomes where reached. CLI and TUI SHALL read the same retained evidence without loading profiles or contacting an engine.

#### Scenario: Failure before readiness

- **WHEN** an engine rejects startup and the user later runs logs with the captured name
- **THEN** the attempt shows the last stage reached, actionable cause and cleanup outcome, even if the profile has since been removed and the daemon exited.

#### Scenario: Normal disconnection

- **WHEN** a ready session is stopped and logs is opened without an argument
- **THEN** the most recently updated attempt appears with readable times and confirmed release, without prompting.

#### Scenario: Concurrent verification and connection

- **WHEN** their events interleave
- **THEN** the two attempts remain separately labeled by kind and start time, and reading history issues no mutation.

### Requirement: Bounded safe event data

Persisted events and public output SHALL use safe labels and allowlisted diagnostic categories. Storage, engine capture, record size and retention SHALL have fixed limits.

#### Scenario: Hostile engine output

- **WHEN** output includes a known bind error beside a secret URL, file path, escape sequence or an oversized unknown line
- **THEN** only the recognized category can reach history, all public streams omit the injected data, and capture cannot block shutdown.

#### Scenario: Rotation or damaged history

- **WHEN** the history reaches its bound or ends with an incomplete record
- **THEN** complete retained attempts remain readable, truncation or missing evidence is labeled, and down remains available.

### Requirement: Distinguish admitted tunnel attempts

An admitted system tunnel SHALL retain its own named attempt, including observed readiness, failure and cleanup events. The attempt SHALL remain readable after the tunnel owner retires.

#### Scenario: Tunnel fails after an earlier proxy connection

- **WHEN** the tunnel loses its helper and releases its resources after an earlier proxy connection with the same profile name
- **THEN** the latest log identifies the tunnel attempt, sanitized reason and cleanup outcome separately from the previous proxy attempt.
