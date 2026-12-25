## ADDED Requirements

### Requirement: Proxy cleanup after loss of daemon control

A serving or starting proxy SHALL retain an accountable process owner capable of bounded cancellation and release when the user daemon exits abruptly. Losing an ordinary client SHALL leave accepted work under daemon control.

#### Scenario: Daemon exits during preflight, service or drain

- **WHEN** the daemon dies with a validator, active proxy or stopping engine
- **THEN** the surviving owner cancels pending work, reaps its own processes and releases its private snapshot when still identifiable.
- **AND** a refused control socket remains untouched by clients. No client infers service state from a stale endpoint or reconnects automatically.
