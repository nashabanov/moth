# Passive observations

## ADDED Requirements

### Requirement: Read retained profile measurements

A verified local client SHALL be able to read retained successful verification durations and original completion times by profile ID and revision through a bounded passive request. Reads SHALL leave the daemon lifecycle, running verification and public status output unchanged.

#### Scenario: Another client measured two revisions

- **WHEN** a new client reads after successful checks of A and B while a third check runs
- **THEN** it receives both retained results with their original times and no probe starts or stops.

#### Scenario: Replacement or missing measurement

- **WHEN** a revision has only failed attempts or its last success has expired from retention
- **THEN** no latency is attributed to it, including from earlier revisions of the same name.
