## ADDED Requirements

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
