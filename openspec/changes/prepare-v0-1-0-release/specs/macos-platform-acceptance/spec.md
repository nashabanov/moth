## MODIFIED Requirements

### Requirement: Evidence of recovery on the release candidate

For 0.1.0 only, physical sleep and wake, Wi-Fi roaming and active reboot SHALL be recorded as unverified limitations and SHALL NOT block tagging or publication. Controlled gateway changes, link loss and remote peer loss remain required.

Release qualification SHALL correlate each required interruption with the observed session, independent network and resource evidence and verified restoration on the candidate. Missing or ambiguous evidence SHALL leave the case unverified.

#### Scenario: Power or network transition

- **GIVEN** an in-scope trial on an isolated Mac with an independent console, a controlled peer with baseline receipts and an awake observer for physical trials
- **WHEN** the Mac sleeps and wakes, changes Wi-Fi or gateway, loses connectivity, loses its remote peer or reboots while active
- **THEN** compare pre-event and fresh observations by session and time, distinguish proxy readiness from delivery and reject direct application or DNS fallback while a tunnel reports ready.
- **AND** verify ordinary delivery and absence of unmanaged resources after recovery and teardown.

#### Scenario: Lifecycle ownership under interruption
- **WHEN** the engine, daemon or helper exits, activation or release is interrupted, clients compete, profiles switch repeatedly or cleanup encounters stale resources
- **THEN** verify bounded outcomes, truthful client state, isolation of late results and preservation of unrelated changes. Trace remaining ownership through explicit recovery and independently confirm release. An unexplained survivor blocks acceptance.

### Requirement: Installed package evidence

Qualification SHALL distinguish staged builds from the unmodified public source and exact proposed release assets. Each applicable channel SHALL demonstrate first use, replacement, reinstall and removal while preserving saved profiles and unrelated network state.

#### Scenario: Candidate before a public tag
- **WHEN** local packages exercise the CLI, menu and pinned engine
- **THEN** record source substitutions, helper setup and removal for CLI packages, shared dependency behavior and post-removal inventory. Leave public installation unverified.

#### Scenario: Remote candidate before the stable tag
- **WHEN** the RC tag fetched from the public repository resolves to the reviewed SHA
- **THEN** qualify installation without creating a stable tag. Verify the source install, CLI and menu using disposable formula pins, the pinned engine and candidate archives. Record substitutions, helper lifecycle, shared dependencies and final inventory.
- **AND** keep stable tap resolution and draft bytes unverified. Repeat affected checks when the candidate changes.

#### Scenario: Tagged source before publication
- **WHEN** the separately authorized stable tag resolves to the reviewed SHA
- **THEN** verify the unmodified public tap and stable source, exercise the exact draft CLI archive and checksum, and confirm that the menu ZIP and checksum stay in CI.

### Requirement: Release decision

Release acceptance SHALL require successful critical recovery and distribution trials, green candidate CI, checked artifacts and accurate public instructions with remaining limitations.

#### Scenario: Incomplete acceptance
- **WHEN** any required evidence is missing or a release blocker remains open
- **THEN** record NO-GO for publication and identify the outstanding observation or correction. A decision to proceed to tagged checks alone cannot authorize publication.
