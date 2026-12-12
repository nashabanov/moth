# Active revision diagnostic admission

## ADDED Requirements

### Requirement: Admit diagnostics against a captured active session

The daemon SHALL supply the pinned input and working directory for a verified owning user's private diagnostic request only when the daemon instance, generation and profile ID and revision match the ready session at admission. The bounded handoff SHALL exclude configuration and credentials from public responses, menu data, arguments and logs.

#### Scenario: Saved revision was removed

- **WHEN** a terminal requests diagnosis of a still ready generation after its saved entry was deleted or replaced
- **THEN** the diagnostic owner receives the original input and the original listener remains usable.

#### Scenario: Delayed launch

- **WHEN** the session was replaced, stopped or lost readiness before admission, including a daemon restart with a reused generation number
- **THEN** reject the request with safe refresh guidance and release no input.

#### Scenario: Interrupted transfer

- **WHEN** a requesting client disconnects or exceeds the frame deadline during handoff
- **THEN** discard the incomplete transfer, release request resources and preserve the serving generation and its ownership.
