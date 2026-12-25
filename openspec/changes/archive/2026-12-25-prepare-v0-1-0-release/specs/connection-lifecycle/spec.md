## ADDED Requirements

### Requirement: Preserve observed snapshot replacements

Cleanup SHALL compare the current snapshot entry with the original file identity and preserve a detected replacement.

#### Scenario: Another file occupies the snapshot path

- **WHEN** the original snapshot is replaced before disconnect
- **THEN** the unrelated file survives and the daemon reports outstanding snapshot cleanup.
- **WHEN** its owner removes the replacement and the user retries down
- **THEN** cleanup confirms absence and releases outstanding ownership.
