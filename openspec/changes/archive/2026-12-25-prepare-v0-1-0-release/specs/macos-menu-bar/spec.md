## MODIFIED Requirements

### Requirement: MB-004 Profile selection

In proxy mode, selecting a saved revision SHALL request activation through shared connection control if disconnected, switch if another revision is active and preserve an identical ready session.

#### Scenario: Connect, switch and select again

- **WHEN** a user selects A while disconnected, then selects B after A connects, then selects B again after B connects
- **THEN** independent status reads show A followed by B, and the final selection preserves B's generation without reconnecting.

#### Scenario: Observe a tunnel

- **WHEN** a system tunnel owns the daemon
- **THEN** keep proxy selection disabled and direct tunnel management to the CLI.

### Requirement: MB-007 Disconnect

Disconnect SHALL submit the shared disconnect action for a ready proxy and SHALL be disabled when disconnected or when a tunnel owns the session.

#### Scenario: Disconnect a ready session

- **WHEN** the user selects Disconnect and the daemon confirms cleanup
- **THEN** the menu reports Disconnected, clears the active marker and disables Disconnect.
