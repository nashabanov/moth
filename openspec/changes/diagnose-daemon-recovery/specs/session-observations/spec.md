## ADDED Requirements

### Requirement: Observable check progress

The daemon SHALL expose check progress and the last completed destination result independently for the current generation. Checking and inspection SHALL preserve destination privacy. A failed destination check SHALL preserve independently verified local readiness.

#### Scenario: A client closes while checking

- **WHEN** the initiating CLI exits after the daemon admits a check
- **THEN** an independent observer sees the pending check and the previous result with its original timestamp. A concurrent check reports a check already in progress. Observation starts no new request.

#### Scenario: A check expires and a new check succeeds

- **WHEN** a timed-out request attempts to reply after a new check has completed in the same generation
- **THEN** the latest result and its completion timestamp still describe the new check, and check progress is idle.

#### Scenario: Switch or down during a pending check

- **WHEN** the generation is drained
- **THEN** its check is settled and a late response cannot change the replacement generation's progress or result.

#### Scenario: Future hardware acceptance after physical sleep

- **GIVEN** a physical Mac with a ready local proxy, an HTTPS request held at an independently awake origin, and a recorded pre-sleep generation and check timestamp
- **WHEN** the Mac sleeps and wakes and the operator submits a distinguishable fresh check after the pending request settles
- **THEN** the observer can distinguish pre-sleep evidence from the fresh check. Confirm post-wake reachability only when the fresh request reaches the origin and the client receives its successful response. Record both clocks, local readiness, pending state, command outcome and time to fresh confirmation. Execution is deferred to a future hardware acceptance run.
