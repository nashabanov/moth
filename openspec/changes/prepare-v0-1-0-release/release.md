# Release decision record

2026-12-18 · **NO-GO for both gates.** [Reproduction and CI evidence](verification.md#hosted-route-retest) covers the tested branch. The replacement-route regression passed three times. The [staged CLI packages](https://github.com/nashabanov/moth/actions/runs/50188506110/job/154779432992) recovered and uninstalled. Keep the earlier uncertainty recorded. The [follow-up](verification.md#candidate-follow-up--2026-12-18) covers isolated link and remote peer loss, menu-only launch, Terminal automation and engine selection. Physical qualification, interactive setup, fresh-user menu checks and CI on the final release commit remain open. The local squash has a distinct identity. Gate B requires a separately authorized tag and draft. Unverified mandatory checks keep their gate closed.

2026-12-23 · [Local package checks](verification.md#local-package-checks--2026-12-23) passed on 4543b1a, including saved-profile replacement and reinstall. [Interactive helper checks](verification.md#a13-helper-authorization--2026-12-23) passed for all three staged CLI channels after the Homebrew fix. Both gates remain closed pending physical, fresh-user, controlled tunnel and final candidate checks.

2026-12-24 · Physical sleep and wake, Wi-Fi roaming and active reboot (A1, A2, A8) are [deferred](acceptance.md#deferred-physical-trials) for 0.1.0. They remain unverified and do not block either gate. Both gates remain NO-GO pending the other required checks.

2026-12-24 · D2 passed on the existing macOS account. The [clean launch](verification.md#d2-current-account--2026-12-24) and [scoped AppleEvents resets](verification.md#d2-terminal-permission--2026-12-24) satisfy first-use acceptance for 0.1.0. No separate account is required.

## Gate A · eligible for separate tag authorization

- [ ] Review accepted, freeze intact, distribution and support statements reviewed. No unresolved pre-tag P0. Each P1 has a fix verified by regression or a documented safe disposition with owner. Record P2 limitations.
- [ ] A3–A7 and A9–A14 passed for each applicable mode, including controlled gateway changes, no direct fallback, independent recovery and cleanup. Fail on broken baseline connectivity, misleading state or unmanaged resources.
- [ ] Green exact-SHA CI including existing 80% workspace gate, installed-engine tests, workspace boundaries, formatting, locked build/test, lint and receipt tests. Link separate single-route, installation, full dual-stack, packages and native menu results.
- [ ] [D1–D5](distribution.md) pre-tag cycles pass, including candidate checksums and tamper controls. Identify all simulated inputs.
- [ ] Public instructions exercised, supported matrix and limitations reviewed, changelog and notes prepared. Only tag-dependent work remains.

Gate A decision / evidence / reviewer — NO-GO. A later GO permits requesting a tag decision only. The public tag exposes formula sources immediately.

## Gate B · eligible for separate publication authorization

- [ ] Revalidate A against tagged SHA, green tag CI and successful draft workflow. Confirm actual stable tap and source checks, engine pin and exact draft archive cycle for D1–D5.
- [ ] Recompute digests and compare draft bytes with the tag workflow. Verify helper pairing, architecture, version and launch. Record actual SHA-256 values. Only CLI tarball and .sha256 attached. Both menu files remain in CI.
- [ ] Verify final draft text, install links, checksum, reviewed limitations and release notes. No unresolved P0 at all. Record evidence and decision owner.

Gate B decision / evidence / reviewer — NO-GO. GO requires every item above and conveys no authority to publish. On any discrepancy hold the draft, record the affected SHA and rerun affected checks after correction.
