# user-diagnostics Specification

## Purpose

Define what a failure message explains, which details are safe to display and how to guide recovery when the outcome is uncertain. [Connection logs](../connection-logs/spec.md) covers retained evidence.

## Requirements

### Requirement: Explain user-facing failures

Whenever Moth presents an error to a user, it SHALL identify the affected input or operation at the most specific safe location known, explain the failed rule or observed condition, and state a concrete correction when known. If the cause is uncertain, it SHALL describe the uncertainty and give a safe next check when available. Human-readable CLI, dashboard and log views SHALL preserve these details when reporting the same failure.

#### Scenario: Known input rule

- **WHEN** a command receives a known option in an unsupported context
- **THEN** the error identifies the option and command, explains where the option is valid and shows a supported invocation using safe placeholders as needed.

#### Scenario: Uncertain outcome

- **WHEN** the daemon reply is lost after a start request and the client cannot establish whether the session started
- **THEN** the error identifies the start request, explains that its outcome is unknown and directs the user to inspect session status before retrying.

### Requirement: Safe diagnostic context

Diagnostics SHALL use known field names, numeric locations, safe operation labels and verified reason categories. They SHALL omit credentials, raw input, user paths and unsanitized engine output, including attacker-controlled text used as a field name.

#### Scenario: Unknown key contains a secret

- **WHEN** a validator detects an unknown key containing a synthetic credential
- **THEN** the message locates the containing setting or line and explains which keys are accepted or where to check them, without reproducing the key or value.
