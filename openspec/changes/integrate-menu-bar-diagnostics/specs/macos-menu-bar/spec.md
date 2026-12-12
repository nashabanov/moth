# Menu bar diagnostics

## Purpose

Let users open a detailed isolated report for the exact revision serving their current connection.

## ADDED Requirements

### Requirement: MB-005 Run diagnostics

Run Diagnostics SHALL be available for a confirmed active profile, request an isolated diagnostic session for its captured revision through the shared diagnostic subsystem and open the detailed result in the user's terminal. The action SHALL be disabled without an active profile.

#### Scenario: Diagnose a live connection

- **WHEN** the user invokes diagnostics while the active proxy is serving traffic
- **THEN** the isolated attempt produces its own terminal result, including any failure, while the original generation and listener continue serving.

#### Scenario: No confirmed active profile

- **WHEN** control is unavailable or no ready profile is confirmed
- **THEN** Run Diagnostics is disabled and no attempt starts.

#### Scenario: Terminal launch fails

- **WHEN** the terminal cannot be opened or launch acknowledgement times out
- **THEN** show sanitized guidance, preserve the serving session and never replay the launch automatically.

#### Scenario: Isolated work ends early

- **WHEN** the user interrupts the check, the terminal exits or the work deadline expires
- **THEN** the shared owner cancels outstanding work, accounts for late acquisitions and drains temporary resources. Report incomplete cleanup when a reporting channel remains available. The serving listener remains usable.
