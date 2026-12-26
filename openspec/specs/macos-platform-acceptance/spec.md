# macos-platform-acceptance Specification

## Purpose

Define the evidence needed to evaluate macOS networking behavior on an isolated test system before claiming support for a tested combination. The [rig record](../../../crates/moth-tunnel-helper/tests/macos/RIG.md) identifies measured combinations. Treat release scenarios as unverified until supported by candidate evidence.

## Requirements

### Requirement: Recoverable test environment

Each acceptance run SHALL use a disposable macOS VM or isolated Mac, an independent console, a restoration procedure and a controlled peer. The report SHALL identify the macOS build, architecture, Moth revision, exact Xray binary and fixture. Passing evidence applies only to that combination.

#### Scenario: Establish and restore the baseline

- **WHEN** the operator prepares a run
- **THEN** capture sanitized interface, selected route and scoped resolver state, identify fixture-owned resources and unrelated controls, verify console access and baseline delivery, and set deadlines for acquisition, requests and cleanup.
- **WHEN** the run ends or a deadline expires
- **THEN** compare final and initial inventories, record outstanding ownership and confirm baseline delivery. If restoration cannot be demonstrated, record the case as inconclusive and recover through the independent console.

### Requirement: Session evidence during network transitions

The acceptance run SHALL compare local readiness, generation, pending and completed checks, traffic samples and deadlines with independent evidence of the network transition and origin delivery.

#### Scenario: Interface loss and restoration

- **WHEN** the fixture interface goes down and comes back during startup, a ready session or an admitted HTTPS check
- **THEN** verify the link and selected route, exclude fallback paths and compare the client's evidence with local negotiation and a uniquely identifiable request at the origin. Record time to fresh local and end-to-end success against a no-transition control.

#### Scenario: Gateway changes while the interface stays up

- **WHEN** the fixture replaces the selected gateway to its peer during each of the same stages
- **THEN** independently confirm the new gateway and unchanged link state. Record both clocks, command outcomes and time to fresh delivery, then restore the original route and repeat the checks.

#### Scenario: A late response races with down or switch

- **WHEN** an old response completes before or after drain begins across a changed network path
- **THEN** confirm the observed ordering and command responsiveness, release of the old generation and absence of old results in any replacement. Verify restoration with an independent local negotiation and fresh origin receipt.

### Requirement: TUN transfer and minimum authority

The TUN trial SHALL establish the minimum demonstrated authority for each operation and verify packet delivery, denial handling and cleanup. Source inspection and configuration validation alone leave runtime feasibility unverified.

#### Scenario: Acquire and carry traffic through the fixture tunnel

- **WHEN** an ordinary user attempts tunnel creation, interface configuration, fixture host-route installation, packet transfer and teardown
- **THEN** record caller, owner, outcome and first denied operation. If additional authority is required, test the narrowest documented grant. Keep the daemon and packet engine unprivileged when testing a helper. Verify the selected interface and a unique payload echoed by the peer, with a negative control without the fixture route.

#### Scenario: Reject unauthorized or out-of-scope requests

- **WHEN** authorization is denied, a client outside the identity policy contacts the candidate helper, or an authorized client requests a resource outside the fixture
- **THEN** verify rejection and compare the resource inventory with its baseline. Include a same-user decoy when the policy distinguishes processes of the same user.

#### Scenario: Release partial acquisitions

- **WHEN** setup is interrupted after interface creation, configuration or route installation, or a fully established tunnel stops normally
- **THEN** account for each descriptor, interface and route. Verify release of owned resources, preservation of unrelated resources, and convergence on repeated cleanup. Record any unresolved release.

### Requirement: Scoped DNS and routing coexistence

The acceptance run SHALL independently verify resolver selection, route selection and reachability before activation, while active and after teardown. Restoration SHALL preserve newer changes made by another owner.

#### Scenario: A concurrent owner changes network state

- **WHEN** an independent fixture changes a resolver or route after acquisition
- **THEN** verify fresh scoped DNS answers and the selected path to the test destinations. On release, confirm that only owned changes were reverted and the independent update still works.

#### Scenario: Tailscale and the candidate configuration share a host

- **WHEN** each service is activated first in turn with split DNS and exit-node fixtures
- **THEN** verify answers for test names in each scope, selected routes and actual destination receipt for each service. Deactivate each service independently and record preserved behavior or the exact conflicting combination.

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

### Requirement: Qualify Apple silicon Homebrew bottles

Release qualification SHALL verify both moth and moth-menu bottles on every advertised Apple silicon target without a Rust toolchain, independently of source builds and CLI archive verification. Local staging SHALL leave registry delivery unverified.

#### Scenario: Clean installation and replacement

- **WHEN** a clean Mac installs each matching formula and upgrades, reinstalls and removes the clients in either order
- **THEN** evidence identifies the poured bottle, expected digest, versions, engine selection and absence of Rust installation or compilation. The CLI retains its matched helper and the app passes signature and launch checks.
- **AND** profiles survive replacement and removal, the other client retains its dependency, and final inventory accounts for all owned resources.

#### Scenario: Fallback and integrity

- **WHEN** an explicit source build is requested or no bottle matches a supported source environment
- **THEN** the pinned source still builds with documented prerequisites and passes the same functional checks.
- **WHEN** a bottle fails integrity verification
- **THEN** qualification fails. A successful source build cannot count as a verified pour.

### Requirement: Separate package promotion from release builds

The existing release workflow SHALL stage bottles without registry writes by default. GHCR promotion SHALL require explicit owner approval for the exact reviewed artifacts. A release tag, candidate build or draft SHALL NOT authorize package publication.

#### Scenario: Publish approved bottle artifacts

- **WHEN** the owner authorizes promotion
- **THEN** only verified Homebrew artifacts for the approved versions and targets may be uploaded. Confirm repository association, description, version, revision, immutable digests and anonymous download before advertising the bottles in the tap.
- **AND** the release retains the CLI tarball and checksum. The standalone menu ZIP stays internal.

#### Scenario: Partial or incorrect upload

- **WHEN** either upload, package identity or anonymous installation check fails
- **THEN** withhold the tap update, preserve the known-good distribution and record the recovery decision before retrying. No silent overwrite is permitted.
