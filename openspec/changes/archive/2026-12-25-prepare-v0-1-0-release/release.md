# Release decision record

**2026-12-25 · Rehearsal complete.** The owner requested a temporary tag, verification and removal. Both gates passed for 23ee497. The [temporary release](verification.md#stable-tag-rehearsal) was removed without publication. Earlier entries below preserve decisions at the time of each trial.

2026-12-18 · **NO-GO for both gates.** [Reproduction and CI evidence](verification.md#hosted-route-retest) covers the tested branch. The replacement-route regression passed three times. The [staged CLI packages](https://github.com/nashabanov/moth/actions/runs/50188506110/job/154779432992) recovered and uninstalled. Keep the earlier uncertainty recorded. The [follow-up](verification.md#candidate-follow-up--2026-12-18) covers isolated link and remote peer loss, menu-only launch, Terminal automation and engine selection. Physical qualification, interactive setup, fresh-user menu checks and CI on the final release commit remain open. The local squash has a distinct identity. Gate B requires a separately authorized tag and draft. Unverified mandatory checks keep their gate closed.

2026-12-23 · [Local package checks](verification.md#local-package-checks--2026-12-23) passed on 4543b1a, including saved-profile replacement and reinstall. [Interactive helper checks](verification.md#a13-helper-authorization--2026-12-23) passed for all three staged CLI channels after the Homebrew fix. Both gates remain closed pending physical, fresh-user, controlled tunnel and final candidate checks.

2026-12-24 · Physical sleep and wake, Wi-Fi roaming and active reboot (A1, A2, A8) are [deferred](acceptance.md#deferred-physical-trials) for 0.1.0. They remain unverified and do not block either gate. Both gates remain NO-GO pending the other required checks.

2026-12-24 · D2 passed on the existing macOS account. The [clean launch](verification.md#d2-current-account--2026-12-24) and [scoped AppleEvents resets](verification.md#d2-terminal-permission--2026-12-24) satisfy first-use acceptance for 0.1.0. No separate account is required.

2026-12-24 · [0.1.0-rc.1 evidence](verification.md#010-rc1--2026-12-24) covers a699678. CI, installation, route and package jobs passed. A13 and staged D1–D5 are complete alongside the earlier interactive checks. The [remote candidate installation](verification.md#remote-candidate-installation) used the RC without a stable tag. The [local corrections](verification.md#helper-handoff-and-cli-progress) change the helper image. Gate A remains NO-GO until the replacement candidate passes affected checks and review. Gate B still requires the stable tag and draft.

2026-12-24 UTC · [RC2 qualification](verification.md#rc2-qualification) passed on 23ee497, including the corrected helper, full CI and staged installation cycles. Gate A awaits final review. Gate B still requires stable source and draft verification.

## Gate A · eligible for separate tag authorization

2026-12-25 · **GO for tag authorization review.** Codex reviewed the candidate. The sole reviewed target is `23ee497bae91178500a72a7a256cd75a7bc35b59` (0.1.0-rc.2). See [candidate evidence](verification.md#rc2-qualification), [matrix review](verification.md#gate-a-review) and [supplemental A11](verification.md#a11-tunnel-profile-handoff). The latter changed only the fixture. The review found no open pre-tag P0.

- 01–03 passed for the required recovery cases. Physical sleep, roaming and reboot remain deferred. Sampled captures cannot establish continuous isolation. Simultaneous daemon and worker loss remains unqualified.
- 04 and 06 passed for candidate packages, CI and documentation. Gate B retains the stable source, draft asset and final copy checks.
- 07 and 08 passed tunnel guidance and retained failure checks. For 09 the release maintainer retains the documented inspection and single retry procedure. The handoff regression and all three upgrade trials passed. The original intermittent failure lacks a definitive attribution. Stop on unknown ownership or a second failure. Scope and MIT licensing resolve 10.
- 11 and 12 stay deferred. Keep the menu ZIP internal. Do not claim notarization, Intel support, continuous protection during route changes, competing VPN compatibility or full qualification on macOS 27.

- [x] Review accepted, freeze intact, distribution and support statements reviewed. No unresolved pre-tag P0. Each P1 has a fix verified by regression or a documented safe disposition with owner. Record P2 limitations.
- [x] A3–A7 and A9–A14 passed for each applicable mode, including controlled gateway changes, no direct fallback, independent recovery and cleanup. Fail on broken baseline connectivity, misleading state or unmanaged resources.
- [x] Green exact-SHA CI for the final candidate including existing 80% workspace gate, installed-engine tests, workspace boundaries, formatting, locked build/test, lint and receipt tests. Link separate single-route, installation, full dual-stack, packages and native menu results.
- [x] [D1–D5](distribution.md) pre-tag cycles pass on the final candidate, including candidate checksums and tamper controls. Identify all simulated inputs.
- [x] Public instructions exercised, supported matrix and limitations reviewed, changelog and notes prepared. Only tag-dependent work remains.

Creating the stable tag requires a separate owner decision. The tag exposes the formula sources immediately and triggers the draft workflow.

## Gate B · eligible for separate publication authorization

- [x] Revalidate A against tagged SHA, green tag CI and successful draft workflow. Confirm actual stable tap and source checks, engine pin and exact draft archive cycle for D1–D5.
- [x] Recompute digests and compare draft bytes with the tag workflow. Verify helper pairing, architecture, version and launch. Record actual SHA-256 values. Only CLI tarball and .sha256 attached. Both menu files remain in CI.
- [x] Verify final draft text, install links, checksum, reviewed limitations and release notes. No unresolved P0 at all. Record evidence and decision owner.

2026-12-25 · **Gate B GO for the rehearsed artifacts only.** Codex reviewed the [tag, draft and installation evidence](verification.md#stable-tag-rehearsal). No unresolved P0 remained for this build. The repository owner retains publication authority. A new tag or build requires a fresh identity, installation and draft review. Never reuse these digests as publication evidence for rebuilt files.
