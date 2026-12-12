# Menu bar acceptance

## Local macOS run

2026-12-12, macOS 27.0.1 (26A434), arm64, Swift 6.4.2, Xray 26.11.9. The tests used private temporary catalog and runtime directories, loopback peers and HTTPS origins with a fixture CA. No tunnel helper or system route changes were required.

From the checkout root, run `scripts/test-macos-menu.sh` with Swift, Rust, Python 3, OpenSSL and Xray available. Set `MOTH_TEST_TERMINAL=1` to additionally open a Terminal.app window. The Terminal trial runs an isolated dashboard and exits it. Terminal may keep the shell window open.

| Trigger | Independent observation | Cleanup |
| --- | --- | --- |
| Render each state under Aqua and Dark Aqua | AppKit produced six distinct icons per appearance with matching accessibility descriptions. Both steady states used an 18 × 18 point logo. The connected image preserved color and every pixel above half opacity had a dominant green channel. The other five icons used native template tinting. The native harness checked accessory policy and absence of a main window. | Both accessory processes exited. No system appearance setting changed. |
| Queue a click while a refresh is pending | A synthetic bridge saw the mutation once. Only the newer disconnected view reached the consumer. | The fixture recorded EOF before the native test process exited. |
| Start with no daemon, activate office from CLI and switch to home in the TUI | The native menu marked office then home. The CLI independently observed home. No daemon socket existed before activation. A single explicit home ping appeared with the original measurement time. | The accessory exited with the same generation still serving. |
| Open Terminal on the live generation using a path with spaces, apostrophe and shell metacharacters | The wrapper verified interactive file descriptors and a change to terminal mode. Status confirmed the same generation after exit. A second explicit ping succeeded. | The dashboard exited on TERM and restored terminal mode. The test covered denial and timeout messages separately with injected results. |
| Switch back to office while the accessory is closed and relaunch | The generation changed, the relaunched menu marked office, and its Disconnect action was visible in the TUI and CLI. Across the trial, home received two explicit HEADs and office received zero. | Status reported disconnected with no outstanding resources. The listener refused connection and daemon shutdown removed the socket. The fixture closed both peers and origins and removed the temporary directory. |

The initial native trial stalled while waiting for a full pipe read. Reading available response chunks resolved it. A separate harness assertion originally selected the header with the same name as a profile. Checking the marked row resolved that ambiguity.

## Extracted local package

On the same Mac, `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh` passed. The script extracted the local ZIP into a temporary directory, verified the nested signature, checked the bundle version against the executable and ran the loopback workflow using that copy.

- Launch Services opened a new accessory instance with a fresh catalog, runtime directory and system-only PATH. The bridge created the catalog without starting a daemon. The test requested termination of that specific instance and confirmed exit.
- In a separate native harness run with the same restricted PATH, selecting office started the bundled client and discovered Xray. CLI status identified office and its loopback origin received one explicit HEAD. After shutdown the listener refused connections and the control socket was absent. The archive test removed its staging directory.
- `tests/packaging/macos-menu.sh target/Moth-arm64-local.zip --release` rejected the ad hoc signature. The signing identity check found zero valid Developer ID Application identities. No archive was uploaded to Apple.

## Workspace verification

Run `cargo fmt --check`, `cargo build --locked`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings` and `python3 scripts/check-workspace.py`. All passed. One initial run reported a different error for a refused socket in daemon_cli. Two subsequent complete runs passed with 204 tests and four ignored. The cause of the initial mismatch remains unconfirmed. The full run after adding the two configuration boundary tests passed with 206 tests and four ignored.

The accessory owns one private bridge process. Existing daemon operations own lifecycle changes. Verification remains daemon-owned and the bridge only reads retained results. Swift receives display names, revision identifiers, states, control flags, measurements and fixed guidance. No new workspace edge, probe, diagnostic process or raw input handoff was added.

## Captured configuration boundary

The lifecycle model already retains the original input. The test `captured_input_lives_until_the_last_resource_is_released` checks the allocation through a weak reference across revision conflict and partial drain. The final resource release drops the allocation. The daemon tests `preflight_rejection_preserves_ready_profile` and `menu_distinguishes_reused_generations_without_disclosing_the_pin` check a surviving generation, distinct daemon identities for equal generation numbers, and exclusion of fixture bytes and working directories from menu status.

The daemon instance UUID identifies a process lifetime. It is visible to the owning user and provides no additional authorization. Keep the private transfer operation absent until the shared diagnostic consumer can be reviewed and tested with it.

## Distribution trials

2026-12-12, macOS 27.0.1 arm64, Homebrew 7.0.20, Swift 6.4.2, Xray 26.11.9.

- `tests/packaging/menu-formula.sh` built the CLI and menu from a staged checkout in a disposable Homebrew prefix with cached Cargo dependencies. Homebrew loaded both formulas and installed the menu twice, using a synthetic packaging revision for the upgrade. Launch Services opened each build from the same opt path and confirmed termination. Relinking the first keg restored the original app path. Removing both menu kegs left the CLI link intact and the CLI reported moth 0.1.0. The trial removed the temporary prefix. An earlier test used a protected Keg method and was corrected to use the public path representation.
- Ran `scripts/package-macos.sh dist`, `sh tests/packaging/macos-archive.sh dist`, `scripts/build-macos-menu.sh --dist dist` and `tests/packaging/menu-release.sh dist 0.1.0` with a fresh output directory. Both archives and their SHA-256 files were present. The CLI helper check passed. The menu archive matched its checksum, architecture, bundle version and ad hoc signatures. Appending bytes to a temporary copy triggered checksum rejection before extraction. No Apple signing credentials were used. The test removed the altered copy and extraction directories.
- `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh target/menu-dist/Moth-0.1.0-macos-arm64.zip` passed against the versioned distribution ZIP. The same Launch Services, Xray discovery, loopback and cleanup checks described above ran on the extracted copy. The GitHub workflow stages assets for draft review. This run created no remote release.

Acceptance of MB-005 and private transfer is tracked separately in [integrate-menu-bar-diagnostics](../../integrate-menu-bar-diagnostics/proposal.md).

## Local Homebrew tap

On 2026-12-12, Homebrew 7.0.20 ran in a disposable prefix on the same arm64 Mac. A temporary bare clone tagged `b9367f9` as `v0.1.0`. The public tag was absent. The unmodified formula resolved 19 dependencies in a dry run. The temporary prefix required building LLVM from source with only 9.5 GiB free. Skipping dependencies hid Cargo from the build environment.

For the installation test, point the temporary formula at the local Git clone with `using: :git` and supply the installed Rust 1.99.0 toolchain as a local build dependency. Keep the repository formula unchanged. Run `brew tap nashabanov/moth file:///path/to/moth.git` and trust the menu, engine and local toolchain formulas in the isolated configuration. Run `brew install` and `brew test` first for `nashabanov/moth/moth-xray`, then for `nashabanov/moth/moth-menu`.

Both tests passed. Homebrew downloaded Xray 26.11.9 and checked out the expected menu commit. The installed app passed strict signature and version checks. The Launch Services harness opened and terminated the installed accessory with private state. With the test Xray first on PATH, `tests/menu/workflow.py` exercised profile switching, loopback receipts, disconnect and listener and socket cleanup using the installed CLI. Homebrew removed all three test packages. The temporary prefix, clone and cache were removed. The original menu remained running.

After the failed Safari trial, the operator selected Homebrew as the primary channel. A local simulation of the release command with both archive pairs confirmed that only the CLI archive and checksum reach the draft. The menu ZIP stays in CI.

## Unverified acceptance

- **Published Homebrew tap.** The local trial used a test tag and local Rust dependency. Fetching the public tag, installing the full dependency chain with the unmodified formula and upgrading from an earlier public release remain unverified.
- **Browser download on a clean Mac.** Before reconsidering public ZIP distribution, download both candidate assets via a browser and follow docs/menu-bar.md. Record the OS build and verify checksum, signatures, version and architecture. Check Finder launch, any per-app approval prompt, accessory appearance, Xray discovery, loopback connectivity and Terminal consent. Keep quarantine and Gatekeeper in place. Quit, stop the test daemon, confirm listener and socket release and remove the test app. Local extraction alone does not establish downloaded-app behavior.
- **Optional notarization.** Only this variant requires a Developer ID Application identity and notary profile. Verify the stapled ticket, final archive checksum and Gatekeeper assessment after extraction. Missing credentials leave this variant unverified and do not block standard distribution.

## Current Mac acceptance, 2026-12-12

The operator selected the current development Mac for manual acceptance (macOS 27.0.1, 26A434, arm64, Xray 26.11.9). Local release verification, the isolated Homebrew trial and `MOTH_TEST_HOMEBREW=1 MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh target/menu-dist/Moth-0.1.0-macos-arm64.zip` passed. The Rust suite passed 206 tests with four ignored. These trials used private fixtures and drained the test listeners.

Safari fetched both files from a temporary HTTP server bound to 127.0.0.1. Safari expanded the archive automatically. The downloaded ZIP in Trash matched the original release checksum (SHA-256 `98d3208eca4207a14c59d7f501f0b3a19714bf5bdc16070dfc8201c44610363b`). Both arm64 executables matched the build byte for byte. The downloaded app retained quarantine and passed strict signature verification. After the launch attempt it was in Trash with no running menu process. Gatekeeper assessment rejected it. The cause of the move to Trash was not established. The server was closed and a connection attempt confirmed its port was no longer listening. No security settings or quarantine attributes were changed.

The separate source build at `target/Moth.app` launched successfully. It detected an incompatible daemon. After confirming the daemon was disconnected with no pending verification or outstanding resources, the client attempted orderly shutdown. The old protocol rejected that request. The kernel-identified owner received TERM after an identity and idle-state recheck. Its socket disappeared before the bundled daemon started. A passive menu read then reported Disconnected with selectable profiles. The source-built accessory and compatible daemon were intentionally left running for manual testing. No user profile was activated by the trial.

The browser-downloaded copy did not pass first launch. A manual per-app consent check and successful launch of the downloaded build remain unverified. The current Mac trial does not establish clean-machine behavior.

## Downloaded ZIP retest

**4.4 result on 2026-12-12 — failed at first launch.** The operator chose the current Mac again and requested separate tracking of the clean-machine limitation. The host ran macOS 27.0.1 (26A434), arm64, with Xray 26.11.9 and Gatekeeper enabled. Moth had already run here. The test used the updated green-icon build from the checkout. No GitHub release was published.

1. Run `tests/packaging/menu-release.sh target/menu-dist 0.1.0`. Serve only the ZIP and its checksum as attachments on an ephemeral loopback port. Download both in Safari. Safari expanded the archive and moved the ZIP to Trash. The recovered ZIP and checksum file matched the staged assets byte for byte. SHA-256 was `3abe9215639179b9a8e0d99e82a417c9aa13657943d4dd497df77f9ee4e4afcd`.
2. Follow the [ZIP verification steps](../../../../docs/menu-bar.md#internal-zip-verification) on a copy of the recovered ZIP under its original name. Both Safari and ditto produced identical app contents with quarantine present. Both executables were arm64, the bundle version was 0.1.0 and strict signature verification passed.
3. Quit the source accessory and reveal the downloaded app in Finder. The operator reported a blocked launch or unavailable approval action. No MothMenu process was running. `spctl --assess --type execute -vv` rejected both quarantined copies with exit status 3. No successful per-app approval was observed. Xray discovery, loopback and Terminal consent from the downloaded app remain unverified.
4. As a control, run `MOTH_TEST_HOMEBREW=1 MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh target/menu-dist/Moth-0.1.0-macos-arm64.zip` on the original staged artifact. This passed Launch Services startup, Xray discovery with a system-only PATH, loopback receipt checks and the interactive Terminal harness. The fixture verified listener closure and socket removal. This control does not exercise first-time consent for the downloaded app.
5. The HTTP server exited and port 57543 refused connections. The verified test downloads and extraction directories were moved to Trash. The source accessory was restored as the only MothMenu process. User status remained disconnected at generation 3. Gatekeeper stayed enabled and no quarantine attributes were removed.

Repeat the clean-Mac scenario before offering a public ZIP. This check is independent of Homebrew installation.
