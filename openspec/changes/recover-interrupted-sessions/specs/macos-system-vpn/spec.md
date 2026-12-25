# Spec Delta

## ADDED Requirements

### Requirement: Confirm system tunnel inactivity across runtimes

A tunnel down request without a local session SHALL require evidence that no system lease or unresolved restoration remains before reporting disconnection.

#### Scenario: Another runtime holds the tunnel

- **WHEN** the enrolled user runs tunnel down in a second runtime while the first is connected
- **THEN** the command fails without changing the first session or claiming disconnection.

#### Scenario: Restoration is incomplete or cannot be queried

- **WHEN** a helper responds to version checks but cannot confirm an idle lease and completed restoration
- **THEN** the command fails within the request deadline and provides sanitized recovery guidance.

### Requirement: Reconcile interrupted helper removal

Approved setup SHALL distinguish a compatible service closed to new sessions from one operating normally.

#### Scenario: Removal stops after admission closes

- **WHEN** uninstall is interrupted after drain and before service removal and the user repeats setup with the same build
- **THEN** setup restores admission or reports a bounded actionable failure while preserving unrelated state
- **AND** after successful setup the enrolled user can activate and release a tunnel without reinstalling.
