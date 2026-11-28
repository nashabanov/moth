## ADDED Requirements

### Requirement: Diagnose proxy listener conflicts

Startup SHALL distinguish affirmative evidence of a conflicting listener on the configured loopback endpoint from an inconclusive ownership check. Diagnostics SHALL identify the affected resource and the next verification step, preserve unrelated listeners and omit sensitive configuration, user paths and engine output.

#### Scenario: Survivor occupies the configured port

- **WHEN** a successor can reach the daemon and startup establishes that another listener occupies the configured proxy port
- **THEN** up fails within the startup budget, identifies the proxy port conflict and directs the user to inspect the configured listener before retrying. The surviving listener continues to serve its owner.

#### Scenario: Ownership could not be verified

- **WHEN** the ownership probe fails or returns incomplete evidence during startup
- **THEN** the session cannot become ready and the diagnostic explains how to check listener ownership without attributing the listener to any predecessor.

#### Scenario: Failure during inspection

- **WHEN** the user stops the session while a diagnostic probe is pending
- **THEN** the controller cancels and settles its work using the existing cleanup contract. A late probe result cannot publish readiness or authorize releasing another process.
