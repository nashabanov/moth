## Purpose

Localize failures of a selected proxy path with isolated, bounded measurements and reproducible explanations on macOS.

## ADDED Requirements

### Requirement: Isolated snapshot lifetime

Every admitted snapshot SHALL capture one pinned revision and own its process, private input, listener, helpers, tasks, clocks, event buffer and cleanup through completion. It SHALL run independently of the primary daemon and other proxy clients without changing user traffic, system proxy, routes, DNS or catalog. A failed start SHALL retain local and independent evidence.

#### Scenario: Concurrent operation

- **WHEN** a snapshot runs with no active session, with the same or different profile active in Moth, or alongside another client
- **THEN** only snapshot requests enter its private endpoint and the original client, catalog and system configuration retain their prior state.

#### Scenario: Port stolen or process lost

- **WHEN** another listener binds the proposed port, ownership cannot be established, or the owned child exits
- **THEN** withhold proxy traffic, report the observed failure, preserve the other listener and reap only owned resources. Reattempt a proven bind conflict within the session budget using a fresh port.

#### Scenario: Deadline or interrupted acquisition

- **WHEN** the session expires or is cancelled during preflight, startup, probing or drain
- **THEN** stop scheduling, settle in-flight acquisitions, retain partial observations and report outstanding ownership until release is verified. A successor encountering ambiguous ownership preserves the resource.

### Requirement: Compatibility follows the published profile matrix

Diagnostics SHALL preserve every accepted outbound option and pinned execution context across supported VLESS and Trojan links and equivalent local JSON, including previously saved revisions, flat and single-server forms, HTTP and SOCKS local listeners and IPv4/IPv6 loopback. Coverage SHALL track every verified row and applicable option in the expanded versioned import matrix.

#### Scenario: A matrix row becomes available

- **WHEN** either scheme gains an advertised transport, security, credential, header, mode, verification, masking or split-download option
- **THEN** its diagnostic copy passes checked launch, carries a labelled request to the fixture origin with equivalent outbound semantics and releases its resources. Document each unavailable signal and each excluded or unverified candidate separately.

#### Scenario: Outbound security fails

- **WHEN** a secure peer rejects verification or credentials
- **THEN** preserve the selected settings, report available evidence and perform no plaintext, alternate transport or alternate-route retry.

### Requirement: Explicit bounded measurements

Each probe SHALL record stable kind, attempt, source, route, result, available endpoint and timing, classified error and visibility limits. Local environment, local proxy, remote controls and end-to-end operations SHALL share cancellation and a finite deadline. Only configured, documented control or explicitly supplied endpoints and services are eligible.

#### Scenario: Offline environment

- **WHEN** DNS or internet controls fail or the engine is unavailable
- **THEN** collect available interface, route, proxy, DNS, address-family, tunnel indicators and local startup evidence. Preserve individual outcomes, including unavailable ICMP, and produce findings and a report offline.

#### Scenario: Routing isolation

- **WHEN** conflicting upper/lower-case proxy variables, bypass rules, PAC or system proxy settings exist
- **THEN** direct controls use no application proxy, the tested request uses only its attributed diagnostic listener, and failure cannot trigger a retry on another route. Record uncertainty about the underlying VPN or TUN path.

#### Scenario: Known hosts and services

- **WHEN** the plan includes a proxy endpoint, a distinct explicit origin, SSH on a custom port or additional named services
- **THEN** report DNS, applicable ICMP and bounded TCP attempts separately per host, port and family. Read a bounded SSH identification without login. Treat TCP controls as independent and mark unknown origins and inapplicable transport controls explicitly.

#### Scenario: Partial path

- **WHEN** local negotiation succeeds but CONNECT, protocol exchange or destination transfer fails
- **THEN** distinguish process health, local negotiation, CONNECT response, transport signals, HTTP status and measured data transfer. Attribute only the observed failure and mark inaccessible later phases unknown or skipped.

### Requirement: Provenance and deterministic findings

A session SHALL preserve separately identified topology nodes and edges, probe attempts, observations, normalized engine events and findings with explicit references. Absolute time, monotonic offsets, available measured intervals, source, route, and evidence limitations SHALL survive replay. Execution, connection, stage outcome and finding confidence SHALL be independent.

#### Scenario: Repeated resets with successful controls

- **WHEN** independent internet, SSH and endpoint TCP controls succeed while repeated diagnostic requests reset
- **THEN** show competing explanations including service rejection, configuration mismatch, transport fault and possible protocol filtering. Expose supporting and contradicting IDs, alternatives and machine-readable missing evidence. Timing proximity or a successful control cannot establish a phase of another connection.

#### Scenario: Incomplete events or changing log formats

- **WHEN** an engine line is unknown, malformed, omitted or truncated, or no origin/egress observation exists
- **THEN** preserve the respective limitation and recorded engine version. Leave unobserved intervals and remote states unmeasured.

#### Scenario: Offline replay

- **WHEN** the same observations and rule version are replayed without network, engine, filesystem access in the analyzer, or a clock
- **THEN** findings, ordering, confidence and evidence references are identical, including alternatives and insufficient-evidence outcomes.

### Requirement: Independently verified platform acceptance

Platform-dependent observations SHALL be advertised with measured scope. Unverified macOS configurations and transport failure signatures SHALL retain prerequisites and pass criteria.

#### Scenario: Gated macOS coexistence trial

- **WHEN** a disposable Mac or guest has an independently observed primary client (Moth and a third-party client in separate runs), a controlled peer, scoped DNS and optional VPN/TUN
- **THEN** record baseline, during-snapshot and post-drain proxy settings, routes, DNS, primary identity and origin receipts. Require uninterrupted primary delivery, a distinct diagnostic path, owned-resource release and no system mutations on success, interrupt and peer failure. Mark unavailable rigs unverified.

#### Scenario: Attribute a transport fault

- **WHEN** an instrumented local peer and origin independently witness a controlled refusal, reset, verification mismatch or stall on a pinned matrix row
- **THEN** compare the client event with a successful control and report the observed phase only within the demonstrated scope. Preserve unknown phases when evidence is generic and independently verify fixture cleanup.
