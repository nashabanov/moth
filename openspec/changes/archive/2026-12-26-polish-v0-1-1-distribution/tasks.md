# Implementation and verification plan

Archived on 2026-12-26 by owner decision with six checks outstanding at closure. The original implementation scope follows. See the owner decision in verification.md for subsequent actions.

Implementation and branch CI approved. See [verification](verification.md) for measured results and partial coverage of open tasks. Do not tag, publish, change remote settings or update live formula pins in this change.

## 1. P0 — Preserve discovery and startup contracts

- [x] 1.1 Reproduce a missing engine with the Homebrew CLI in an isolated fresh shell. Start with one failing test for a packaged fallback using a synthetic executable and opt symlink. Verify failure for the expected reason. Repeat red, green and refactor for each behavior below.
- [x] 1.2 Separate candidate order from filesystem checks in the existing Xray adapter. Cover unset, empty and relative PATH, duplicate candidates, inaccessible files, directories, missing execute bits, symlinks, absent dependency, nonstandard prefix and ordinary archive/source builds. Avoid global test environment mutations.
- [x] 1.3 Exercise two eligible installations with a sentinel fallback. Confirm the first wins, including rejection of incompatible, malformed, stalled or failing version probes without running the sentinel. Assert exact validation and launch path, cancellation, deadline and cleanup with the existing gated engine tests.
- [x] 1.4 Test opt retarget, removal between preflight and launch, reinstall, explicit retry, active session continuity and failed switch preservation. Use deterministic event sequences and confirm the old session independently.
- [x] 1.5 Supply the formula opt path to both client builds and preserve GUI compatibility search. Verify CLI-first and menu-first daemon reuse, isolated ping, worker and tunnel selection. Confirm no privileged engine lookup or new path-bearing IPC.
- [x] 1.6 Test and fix misleading missing-engine, unsupported-version and invalid-config guidance in the shared faults. Check CLI, dashboard, menu and logs for consistent safe next steps. Reuse daemon_cli negotiation and helper tests for old peer, refused endpoint, wrong helper, interrupted uninstall and repeat setup. Change behavior only for a demonstrated regression within existing contracts.

## 2. P0 — Align distribution metadata

- [x] 2.1 Apply the [metadata table](design.md#metadata). Check all nine packages with `cargo metadata --locked --no-deps --format-version 1`, including inherited versions, empty publish allowlists, targets and readme paths. Compare dependency graph and lockfile against 0.1.0.
- [x] 2.2 Stage the two 0.1.1 client formulas with identical reviewed source pins and unchanged 26.11.9 dependency. Check descriptions, caveats, formula tests, helper digest, native bundle version and signatures. Keep install free of enrollment side effects.
- [x] 2.3 Derive archive paths in the package rig from candidate metadata. Preserve intentional stale 0.1.0 cache controls. Exercise the existing cache regression in isolation without creating a release tag. Separate fixture engine setup from the tested client's PATH.

## 3. P0 — Stage Homebrew bottles without publication

- [x] 3.1 Extend the existing release workflow with an arm64 build job for both formulas, build-only rehearsal and a separate protected promotion mode. Test event conditions for PR, dispatch, RC and stable refs without creating tags. Prove builds cannot publish packages and dispatch cannot create drafts. Preserve CLI release assets and internal menu artifacts.
- [x] 3.2 Build both bottles and JSON in the staged tap following the [GHCR sequence](design.md#apple-silicon-bottles-and-ghcr--p0). Record exact Homebrew version, source and tap SHAs, OS target, rebuild number, Cellar requirements and checksums. Inspect the prebuilt Xray dependency and confirm it needs no Rust build.
- [x] 3.3 Verify the OCI layout locally, including correct repository URL for the nonstandard tap name, descriptions, versions, package names, layer digests and manifest bindings. Test wrong revision, changed digest, missing approval, stale artifact, existing version and partial upload using fixtures only. Exercise rollback of proposed blocks in a disposable tap.
- [ ] 3.4 On a clean Apple silicon Mac with Homebrew prerequisites but no Rust, Cargo, rustup, cached client kegs or credentials, pour each staged bottle. Check receipts for poured_from_bottle, capture selected binary versions and show no Rust installation before or after. Verify default selection with a local bottle fixture, then upgrade from 0.1.0, reinstall, uninstall in both orders and repeat first use. Check app signature, launch, paired helper and preserved shared dependency. A forced local pour alone cannot prove default GHCR selection.
- [x] 3.5 In a separate environment verify explicit `--build-from-source` and unmatched-target source fallback with build prerequisites. Reject tampered bottles as failed qualification. Record the reviewed artifact manifest, permissions, rollback rehearsal and unverified registry checks. Stop before package upload.

## 4. P0 — First use and public documentation

- [x] 4.1 Apply the [README plan](design.md#readme-and-guides) and perform the timed cold read. Include authentic captures or put missing capture requirements in the two existing guides. Verify image privacy and accessibility.
- [x] 4.2 Make Installation the canonical CLI recipe. Remove mandatory Xray exports and bare engine checks only from formula instructions. Keep archive and source requirements explicit. Cover upgrade, reinstall, menu-only management, removal and rollback from a fresh shell. Update Troubleshooting and First connection in the same patch.
- [x] 4.3 Record 0.1.0 as shipped, distinguish current guides from historical evidence and preserve pending proposals. Audit version examples in development and menu testing. Prepare user release copy and a changelog entry without claiming publication.
- [x] 4.4 Validate relative paths, case, anchors, images and pinned links in root, documentation, extracted archive and rendered release copy. Package needed local assets or rewrite repository-only links to the release ref. Confirm core guides work offline. Report historical link defects separately.

## 5. P0 — Distribution and CI evidence

- [x] 5.1 Run `openspec validate polish-v0-1-1-distribution --strict`, `python3 scripts/check-workspace.py`, `cargo fmt --check`, `cargo fmt --all --check`, `cargo build --locked`, `cargo test --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`. Use synthetic loopback fixtures. Require full candidate CI via workflow dispatch on the reviewed SHA, both jobs, helper receipts, installed Xray tests and at least 80% workspace line coverage.
- [x] 5.2 Build into a fresh dist directory with `scripts/package-macos.sh dist` and `scripts/build-macos-menu.sh --dist dist`. Run `sh tests/packaging/cli-release.sh dist 0.1.1` and `tests/packaging/menu-release.sh dist 0.1.1`. Verify exact names, recomputed checksums, tamper rejection, architecture, offline guides, paired helper and ad hoc signatures.
- [ ] 5.3 Repeat archived D1–D5 on disposable Apple silicon environments. Record staged substitutions. Test Homebrew CLI, menu alone and together, keg-only Xray, extracted CLI and locked source install. Check first use, replacement from 0.1.0, reinstall, rollback, profile continuity, independent removal order and last dependency cleanup. Run GUI and Terminal permission tests with synthetic data.
- [ ] 5.4 From a fresh login shell with Homebrew available and no PATH Xray, use the documented tap, trust and install steps. Prove `command -v xray` finds nothing. Run `moth edit`, `moth up office`, configure a test app, `moth status`, `moth ping office`, check an independent origin receipt, clear the app proxy, run `moth down` and `moth daemon down`. Verify selected engine identity and listener reuse. Repeat from Launch Services and with an explicit PATH selection. For archive and source use documented engine provisioning.
- [x] 5.5 Separately, on the authorized isolated rig, exercise `moth tunnel setup`, `moth tunnel up office`, `moth status --json`, fresh resolver and IPv4/IPv6 origin checks, `moth tunnel down`, daemon shutdown and `moth tunnel uninstall`. Cover denial, repeat setup, interruption and removal. Verify routes, DNS, helper files, job, child processes and baseline delivery after cleanup.
- [ ] 5.6 Repeat required A-series recovery and ownership trials from the [archived matrix](../2026-12-25-prepare-v0-1-0-release/acceptance.md), the RC3 recovery fixture, single-route, installation, full dual-stack and separate package jobs. Follow the [current acceptance contract](../../../specs/macos-platform-acceptance/spec.md). Record the manual matrix below, failures and unresolved observations. Require green evidence for affected changes.

### Manual regression checklist

Use an isolated Mac with independent console, awake observer, controlled peer, restoration procedure and bounded probes. Record OS/build, architecture, revision, package source, Xray hash, trigger, timestamps, deadlines, session generation, independent observations and verified cleanup. Capture baseline inventory and use fresh unique requests before and after each trigger. Test proxy and tunnel separately.

| Trigger and prerequisites | Pass criteria | 0.1.1 |
| --- | --- | --- |
| Physical sleep and wake during service and pending HTTPS | Compare readiness with new origin receipts and resolver evidence. Reject stale success. Verify explicit recovery and drain. | Unverified |
| Roam between two controlled Wi-Fi APs | Verify actual association and gateway change independently. Check fresh delivery and no direct traffic or DNS fallback while tunnel reports ready. | Unverified |
| Reboot during an active session with out-of-band access | Inspect login state before a new start. Confirm no stale readiness, unintended reconnect or orphaned resources. Check ordinary connectivity and explicit restart. | Unverified |
| Replace a route or gateway with link up, then restore | Compare route selection, resolver and peer receipts during startup, ready and pending verification. Preserve newer unrelated changes. Confirm truthful state and restoration. | [Partial](verification.md) — gateway and three route replacements passed on the hosted rig | |
| Link loss and remote peer loss separately | Verify trigger independently, observe bounded failure or fresh proof, reject late results and verify recovery and cleanup. | [Partial](verification.md) — hosted tunnel link loss and local proxy peer loss passed | |

Stop on unknown ownership. Restore via the independent console and record inconclusive results. Never infer continuous isolation from sampled observations. Intel, full routing on 27.0.1, competing VPNs and simultaneous daemon/worker loss remain outside verified claims. Preserve the existing limitations unless separately qualified.

## 6. P1 — Optional polish

- [x] 6.1 Check whether native build number 2 improves package identification without changing the app identity. Verify the built plist and both signatures if adopted.
- [ ] 6.2 Review the signed-out sidebar and [manual settings checklist](design.md#manual-github-settings-checklist--owner-approval-only) with the owner. Record discrepancies without changing settings.

## 7. P0 — Final presentation and qualification

- [x] 7.1 Test and polish dashboard hierarchy, revision-specific timing, compact layouts, selection, pending work, Unicode and monochrome operation.
- [x] 7.2 Test native menu summary, historical measurements, active revision fallback and existing actions without new probes.
- [x] 7.3 Refresh real synthetic previews, logo, badges, Homebrew commands and guides. Check links and release copy.
- [ ] 7.4 Repeat available candidate checks and classify earlier evidence, outstanding hardware, approval dependencies and inherited limitations. Retain all original gates.

### Freeze evidence

The [8a4c29b record](verification.md#final-presentation-pass--8a4c29b) separates branch checks from earlier and publication-dependent results. Task 3.5 used an isolated prefix, the existing Rust compiler and a deliberately unmatched test bottle tag. It does not qualify clean default installs. Tasks 3.4, 5.3 and 5.4 retain the clean-host, stock installation and permission checks. Task 5.6 retains the physical matrix and interrupted trial record. Task 6.2 awaits the owner. Task 7.4 remains open for [final helper qualification](verification.md#follow-up-on-the-frozen-product-revision). The package run passed, but a full retry exited with an unverified uninstall outcome. No acceptance scope changed.

## Workflow follow-up

- P0 before release, separately authorized. Repeat remote candidate installation and Gate A review. After a separately approved stable tag, verify the unmodified tap and source, tag CI, exact draft bytes against Actions, SHA-256, release links and two CLI assets only. Preserve menu artifacts in CI. Record Gate B separately. Missing mandatory evidence means NO-GO. Neither gate authorizes publication.
- P0 after explicit GHCR approval only. Check both package pages, versioned digests, repository linkage, owner-approved visibility and anonymous pulls. Repeat clean default pours without Rust, upgrades and removal against the proposed tap, then the approved public tap. A missing result or source build leaves GHCR delivery unverified. Keep these records separate from the release decision.
- Deferred. Reconsider a recording only for a demonstrated comprehension gap. Keep public menu ZIP distribution, notarization and new platform claims outside this patch. Leave later roadmap milestones unchanged.
