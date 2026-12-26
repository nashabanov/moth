## ADDED Requirements

### Requirement: Resolve Xray for a packaged installation

For each new engine attempt Moth SHALL use the first canonicalizable executable regular file named `xray` on the launching daemon's inherited PATH. If none qualifies, a Homebrew installation SHALL try its own stable `moth-xray` dependency before any existing menu-specific compatibility paths. Selection SHALL require no runtime brew process, downloads or shell changes.

#### Scenario: Clean installation

- **WHEN** a Homebrew CLI or companion starts a daemon with no Xray on PATH and the dependency is installed
- **THEN** proxy startup, isolated verification and applicable CLI tunnel startup use the dependency with the same version and configuration checks as PATH discovery.

#### Scenario: Equivalent environments

- **WHEN** CLI and menu have the same inherited candidates and installed formula dependency
- **THEN** both select the same executable. Standalone archive and source CLIs continue to use PATH alone.

#### Scenario: Existing selection wins

- **WHEN** PATH contains a non-executable entry followed by two executable Xray installations and a packaged fallback exists
- **THEN** Moth selects the first executable and skips the non-executable entry.
- **AND** if the selected version is incompatible or unverifiable, Moth reports the failed check and required version without attempting another binary or launching a session.

#### Scenario: No usable candidate

- **WHEN** all applicable candidates are absent, broken links, directories or non-executable
- **THEN** startup fails with a sanitized missing-engine diagnostic and a concrete install or repair step. A failed switch preserves a serving generation under the existing switch contract.

#### Scenario: Upgrade or removal during a launch

- **WHEN** an opt link changes after selection
- **THEN** version checking, configuration validation and launch use the same canonical path. If it disappears before launch, the attempt fails and drains acquired resources within the existing deadlines without selecting a substitute.
- **AND** a later explicit attempt resolves again and checks the current installation.

#### Scenario: Shared daemon

- **WHEN** another client with a different environment contacts a running daemon
- **THEN** it cannot replace the daemon's search environment or redirect an active session. An explicit restart with the matching client picks up the new launch environment.
