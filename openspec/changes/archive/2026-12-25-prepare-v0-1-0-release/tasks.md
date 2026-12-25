# Tasks after proposal review

Use [finding IDs](readiness.md), [A cases](acceptance.md) and [D cycles](distribution.md). For each confirmed defect, run one failing observable test first, implement the smallest correction, refactor on green and attach regression and cleanup evidence. Preserve ADR 0005 and public contracts. Separate privileged trials from normal tests.

See [local and hosted results](verification.md) for partial evidence on open tasks. Recheck affected cases on the final commit.

## 1. Resolve high-risk evidence gaps

- [x] 1.1 Record candidate identity and fixture baselines. Reproduce A6/A10/A14 proxy crashes and retries using current CLI barriers. Account for each survivor and verify decoys untouched.
- [x] 1.2 Run isolated installation and full dual-stack cases A5–A7/A14 including route replacement. Attach ordered capture, status and restored inventory for 02 and 08.
- [x] 1.4 Run A3/A4/A9/A10 with peer and acquisition barriers. Verify cancellation, time bounds, late responses and resource release.
- [x] 1.5 Exercise A11/A12 across all clients. Verify generation ordering, drain counts and tunnel guidance for 07. Document observed limitations.

## 2. Verify candidate distribution

- [x] 2.1 Verify [local package and profile continuity](verification.md#local-package-checks--2026-12-23) for A13 and staged D1–D5. Exercise replacement, rollback, reinstall, menu controls and both removal orders with synthetic profiles. Record substitutions and cleanup for 04 and 09.
- [x] 2.2 Check both candidate archive pairs and rejection of altered copies. Attach version, helper pin, signature and menu workflow results.
- [x] 2.3 Verify [interactive helper authorization](verification.md#a13-helper-authorization--2026-12-23) for staged D1, D4 and D5. Check denial, repeated setup, synthetic upgrade, removal and proxy recovery.
- [x] 2.4 Verify [D2 first launch](verification.md#d2-current-account--2026-12-24) with a clean catalog and runtime, profile selection, ping display, [Terminal denial and consent](verification.md#d2-terminal-permission--2026-12-24), disconnect, quit and removal.
- [x] 2.5 Complete A13 on clean targets per [distribution](distribution.md). The [RC checks](verification.md#010-rc1--2026-12-24) covered engine selection, interrupted upgrades, active removal, retry controls and staged reinstalls. [Live CLI startup and teardown](verification.md#detached-tunnel-startup--2026-12-24) passed with the DNS directory fix.

## 3. Prepare public material and pre-tag decision

- [x] 3.1 Apply the reviewed public-docs.md plan. Verify Quick Start, recovery and removal from a clean install, offline links and matrix against peer evidence. Resolve 10 with the owner.
- [x] 3.2 Review CHANGELOG.md and draft notes against delivered scope, migration and limitations. Reserve real screenshot slots. Confirm no public menu ZIP.
- [x] 3.3 Run cargo fmt --check, cargo build --locked, cargo test --locked, python3 scripts/check-workspace.py and openspec validate prepare-v0-1-0-release --strict. Attach green exact-SHA CI and reconcile any candidate changes against prior evidence.
- [x] 3.4 Record Gate A in release.md with evidence and outstanding tag-only checks. Stop on any pre-tag blocker.

## 4. Verify installation and publication inputs

- [x] 4.1 Verify the [remote RC installation](verification.md#remote-candidate-installation) without a stable tag. Match the candidate SHA, exercise D1–D5 and record substitutions and removal.
- [x] 4.2 Repeat [affected checks on RC2](verification.md#rc2-qualification) containing the [helper handoff correction](verification.md#helper-handoff-and-cli-progress). Require green exact-SHA CI, installation and package jobs and verify the new CLI and helper pair before Gate A.
- [x] 4.3 After separate stable tag authorization, verify matching SHA, green jobs, unmodified tap and stable source installation, and exact draft cycles per distribution.md.
- [x] 4.4 Verify exact artifact pairs, digests, draft attachment list and final text. Record Gate B with zero unresolved P0 required for GO. Do not publish.
