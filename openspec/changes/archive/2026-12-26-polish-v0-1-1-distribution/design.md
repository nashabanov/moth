# Distribution and repository design

## Context

Audit on 2026-12-26 against [v0.1.0](https://github.com/nashabanov/moth/releases/tag/v0.1.0), main at `8bac5d9`. Paths below are repository relative. This is a source and public metadata review. No clean-machine or physical test of 0.1.1 has run.

| Evidence | Finding and consequence |
| --- | --- |
| `AGENTS.md`, `openspec/adr/0005-workspace-boundaries.md`, `openspec/specs/{connection-lifecycle,daemon-control,user-diagnostics,macos-menu-bar,macos-system-vpn}/spec.md` | Keep probes in the Xray adapter, state pure, diagnostics bounded, menu an ordinary client, helper privileged only for its existing duties. The two open diagnostics proposals are separate work. |
| `openspec/changes/archive/2026-12-25-prepare-v0-1-0-release/{distribution,release,verification}.md`, `2026-12-25-recover-interrupted-sessions/verification.md` under the same archive | The temporary rehearsal covered an older commit. RC3 qualified e924067, including interrupted cleanup, formula cache reuse and helper recovery. Both client formulas still pin e924067. Product code matches 8bac5d9. Keep full revision pins and the old-tag cache test. No reuse of archive hashes. |
| [Tag CI](https://github.com/nashabanov/moth/actions/runs/51863152433), [archive workflow](https://github.com/nashabanov/moth/actions/runs/51863152450), `.github/workflows/release-macos.yml` | Published 0.1.0 has a CLI tarball and companion SHA-256, with the ad hoc signed menu ZIP retained in Actions. Release text covers verification and limits but omits a direct install path near the top. No package publishing job. |
| `README.md`, `docs/{README,profiles,roadmap,release-notes}.md` | Transport details appear twice before the user needs them. No preview. The roadmap still freezes 0.1.0. The root already has only standard project, build and contributor files. Keep it intact. The guide index already splits tasks from development. |
| `scripts/package-macos.sh`, `tests/packaging/macos-archive.sh` | Ten offline guides and selected link rewrites. README links to `docs/share-link-matrix.md`, absent from the archive. New relative preview paths would break there too. A repository-only file existence scan found no missing local Markdown targets in root and docs. Anchors and packaged links need separate validation. |
| `Formula/moth.rb`, `docs/{installation,getting-started,troubleshooting}.md` | The dependency is keg-only. Mandatory export and bare `xray version` conflict with a fresh shell. The latter can inspect a different engine from the daemon. |
| `crates/moth-core/src/lifecycle.rs`, `crates/moth-transport/src/ipc.rs`, `tests/daemon_cli.rs` | MissingBinary suggests only PATH. InvalidConfig refers to JSON fields in README that live in Profiles. InvalidFrame already warns about the old daemon. Preserve uncertainty and negotiation before sending profile input. No open GitHub issues at audit time. No further daily-use bug is assumed. |
| `tests/packaging/menu-formula.rb:53`, `crates/moth-tunnel-helper/tests/macos/ci_packages.sh:81–87` | The menu fixture prepends the engine directory. The rig passes an explicit engine directory and hardcodes 0.1.0 archive paths. Existing success cannot establish clean-shell discovery. |

## Goals / Non-Goals

A first reader should identify the product, supported platform and first connection commands within one minute. Installation and network timing are outside that target. Retain the current CLI, TUI, AppKit companion and optional helper. No subscriptions, protocols, transports, expanded diagnostics, automatic reconnection, routing policy, GUI, service, public API, telemetry, application dependencies, broad refactors or workspace changes. No website, funding, community templates, SECURITY.md, CODE_OF_CONDUCT.md, crates.io or application container images. Preserve 0.2.0 and subsequent priorities.

## Decisions

### Xray selection

`src/launcher.rs` detaches the current executable in / with the launch environment. `crates/moth-daemon/src/{proxy,tunnel}.rs` spawn workers. `crates/moth-xray/src/engine.rs:30–40,210–253,747` selects once, runs version and exact private configuration checks, then launches with a cleared child environment. No supported Xray path flag, profile field or dedicated runtime override was found. Profile file paths select configuration only.

1. Preserve inherited PATH order, including existing empty and relative component semantics. Skip missing, non-regular, non-executable or uncanonicalizable entries. An unset PATH has no inherited candidates. Never let a later client supply a path over IPC.
2. Both formulas supply the dependency's absolute `opt_bin/xray` as a build input, e.g. `MOTH_PACKAGE_XRAY` read by Rust via `option_env!`. Require an absolute path and preserve the opt symlink at build time. Keep this value out of the privileged helper. No runtime override, Cellar pin, global prefix scan, shell startup change, wrapper, download or brew invocation. A wrapper risks changing executable identity and helper pairing.
3. For the app, put the same opt directory ahead of the existing compatibility suffix in `macos/MenuBar/Bridge.swift:27` after the inherited entries. Pass the formula value through the built Info.plist before signing in `scripts/build-macos-menu.sh`. Preserve the existing /opt/homebrew and /usr/local moth-xray then generic bin suffix for legacy GUI launches. Local app builds keep their current behavior. A duplicate last Rust check is avoidable by deduplicating candidates where practical. The embedded CLI still works when invoked directly. Standalone source and archive CLIs have no packaged fallback. Test with the build variable absent. Avoid ambient leakage into ordinary release builds.
4. Prefer the first eligible file even when another version would pass. Canonicalize at attempt time. Reuse that path for bounded version (exact 26.11.9), validation and launch, including a gated switch. Never try the next candidate after selection fails. Canonicalization does not pin an inode against in-place replacement. Preserve existing checks and avoid stronger identity claims. Do not retry or relax validation. Keep existing stop handling, five-second preflight stage budgets, readiness deadlines and owner-led drain.
5. The first daemon's environment governs all clients. Different GUI and terminal PATHs can intentionally select different engines on cold start. A running session never migrates. A later explicit attempt resolves the current opt target again, including after reinstall. If all candidates vanish, fail with repair guidance. If the selected file disappears mid-attempt, fail at the observed stage and clean up. Preserve the old session on failed switch preflight.

Use the existing fault categories across CLI, TUI, logs and menu where shown. Distinguish missing, failed version check, permission/spawn failure and daemon protocol uncertainty. Suggest checking the first PATH candidate or repairing moth-xray, verifying 26.11.9 and stopping the prior daemon with its matching client after inspecting state. Never echo user paths, input or subprocess output. Avoid blanket kill, automatic helper reinstall or claims that a timeout proves absence.

### Final interface pass

Keep the existing Ratatui view and keys. Use palette colors, text markers, emphasis and display-cell widths. Respect NO_COLOR. Use the existing passive status variant with retained menu measurements at the same cadence. Match successful local history by exact revision and completion second. Leave latency blank on mismatches and fall back to ordinary status on an incompatible reply. Keep prior checks separate from pending work. Drop secondary columns first on resize.

Keep native menu items and checkmarks. Put the captured revision and original measurement time in the header tooltip and accessibility description, with a visible fallback for an absent or edited row. Keep the last successful duration in its own row and explain its age on inspection. No new polling, probes, IPC, persistence format or release gates.

### README and guides

Exact opening copy

> # Moth
>
> An Xray client for macOS with a terminal dashboard, menu bar and system tunnel.
>

1. Use that opening and present Apple silicon and Xray 26.11.9 early.
2. Keep only latest release, CI, Codecov and MIT badges.
3. Show the real terminal dashboard followed by the smaller native menu. Use the existing moth drawn by `macos/MenuBar/Presentation.swift` in context. Reuse the tracked mark at 48–64 pixels and update both captures. Avoid a new logo, hero art or animation.
4. Limit capabilities to named profiles, switching from shared clients, explicit HTTPS checks and local status/logs.
5. Show one Homebrew CLI path. Keep the executable tap, trust and install block in `docs/installation.md` as the source of truth. Mirror only those three commands in README. Link the full guide, archive, source and menu.
6. Give a synthetic `moth edit` example with replacement and plaintext-storage warnings. Show `moth up office`, configure the app from the printed endpoint, `moth status`, `moth ping office`, clear the app proxy, then `moth down`. Explain local readiness versus HTTPS and app delivery. Link the optional administrator-approved `moth tunnel setup` path and dual-stack requirement here.
7. Summarize VLESS and Trojan via share links or local JSON and link the existing table in `docs/profiles.md#share-link-compatibility`. Keep aliases, TLS, REALITY, none, Vision and limits there. Link evidence from Profiles. Distinguish tested tunnel builds 26.7.2/26.7.3 from local-only 27.0.1 and unverified Intel and physical transitions.
8. Point to First connection, Troubleshooting, the user index and Changelog. Group contributor setup and ADR/OpenSpec links under development in the index. Mark 0.1.0 shipped in the roadmap with the release link. Preserve historical notes, ADRs, studies and changelog entries.
9. Keep the MIT license link. Check narrow GitHub rendering and a one-minute cold read, using Ghostty, mise, ripgrep and lazygit as references for restraint only.

Capture requirements for `docs/terminal-dashboard.md` and `docs/menu-bar.md` if missing. Use an isolated GUI account or clean runtime with synthetic Office and Lab profiles and loopback fixtures. Capture the real dashboard showing selection, state and shortcuts, then the open native menu showing the moth, active profile and disconnect action. Crop to relevant UI, exclude prompts, other status items, names, credentials, URLs, public addresses and notifications. Review pixels and metadata at full size, remove metadata, use readable PNGs and descriptive alt text. Keep the terminal image legible on mobile. Document unavailable shots with these criteria and omit broken placeholders. A recording adds maintenance without explaining another required interaction.

### Metadata

All nine Cargo manifests inherit 0.1.0, edition 2024, MIT and publish=false. Only the root and helper have descriptions. Keep the root default binary and all names. Set workspace version 0.1.1 and refresh only local lock entries. Inherit repository `https://github.com/nashabanov/moth` and authors `["Nikita Shabanov"]` from the MIT attribution. Use root readme `README.md` and readme=false for internal packages. Omit redundant Cargo homepage, registry keywords and categories. Keep publish=false everywhere, including the two distributed binaries.

| Package under crates/ unless root | Proposed description |
| --- | --- |
| moth (root) | Xray client for macOS with a terminal dashboard and system tunnel |
| moth-tunnel-helper | Privileged helper for Moth system tunnels on macOS |
| moth-core | Session lifecycle and ownership for Moth |
| moth-daemon | Shared session control for Moth |
| moth-profiles | Named profile storage and import for Moth |
| moth-transport | Local client and daemon communication for Moth |
| moth-tui | Terminal dashboard for Moth |
| moth-user-paths | User identity and private path checks for Moth |
| moth-xray | Xray validation and process supervision for Moth |

Use the root description for `Formula/moth.rb`, “Menu bar companion for Moth on macOS” for moth-menu and “Xray engine for Moth on Apple silicon” for moth-xray. Retain the repository homepage, arm64/macOS constraints, Rust build dependency for clients, the shared keg-only dependency, upstream checksum and separate engine version. Keep Moth MIT licensing separate from upstream. Align caveats with optional tunnel setup, matched upgrades and safe removal. Test versions, both binaries, keg isolation, signatures and no public menu CLI link. Keep `macos/MenuBar/Info.plist` identifier com.github.nashabanov.moth.menu, executable MothMenu, name Moth, LSUIElement and AppleEvents purpose. Keep Cargo-derived short version. P1 assess increasing the static build number 1 to 2 with a bundle test. Avoid changing identity or permissions.

### Apple silicon bottles and GHCR — P0

Distribute two [Homebrew bottles](https://docs.brew.sh/Bottles) as OCI artifacts via GHCR. A keg includes Homebrew installation metadata, so renaming the CLI archive cannot work. Keep both Rust dependencies build-only. Keep `moth-xray` keg-only and checksum-pinned to the upstream arm64 ZIP. Its install copies a binary without compiling Rust. A third bottle would duplicate hosting and add an independent release and redistribution obligation without removing a compilation step. Revisit only if the upstream model changes.

**Proposed release sequence**

1. Extend `.github/workflows/release-macos.yml` with a read-only bottle job and a build-only manual dispatch for rehearsals. Explicitly guard the existing draft job with a stable tag push check so a dispatch cannot create a draft. Keep the existing archive job and its two public CLI assets unchanged. Retain the internal menu ZIP. A menu keg is a newly distributed ad hoc signed binary. Test real first launch and permission prompts before claiming support. Never bypass macOS protections.
2. Stage the tap at a reviewed commit with both client formulas pinned to one immutable 0.1.1 source SHA. Record the source, tap and workflow SHAs separately and verify product inputs match. Do not fetch mutable HEAD as the build source. Use one native arm64 macOS 26 target initially. Derive the exact bottle tag and Cellar constraints from Homebrew output. Advertise only tested combinations, with the standard /opt/homebrew prefix. Keep explicit source builds for other supported combinations.
3. In a clean build prefix run `brew install --build-bottle` per fully qualified client and `brew bottle --json --root-url=https://ghcr.io/v2/nashabanov/moth` for each installed keg. Retain the tarballs, JSON, proposed bottle blocks, tool versions and hashes in Actions. Generate both formula changes together using Homebrew merge tooling in a disposable tap. Never declare relocation safe by hand. Compare independent rebuilds for equivalent contents and explain differences in timestamps or signatures. Promote only the exact verified bytes.
4. Verify offline before any registry write. Check formula name, version and rebuild, architecture, toolchain, minimum OS, dependencies, checksums and bottle filename. Test local pours in a fresh standard prefix, helper pin after relocation, signatures, correct opt lookup and independent launches. Fail on changed archives, wrong target, broken signatures, unexplained differences or a build-prefix reference. Retain source, CLI archive and installed-engine qualification in parallel. Staging proves no public registry behavior.
5. Assemble a review manifest binding each package, version, platform, source and tap revisions, Actions run and artifact IDs, bottle SHA-256 and OCI digests. Use Homebrew-compatible OCI indexes and bottle layers only. Expected package paths are `ghcr.io/nashabanov/moth/moth` and `ghcr.io/nashabanov/moth/moth-menu`. Check the generated references before approval. Preserve Homebrew's version and rebuild convention. No Dockerfile, runnable application image or floating latest tag.
6. Only after separate explicit package approval, promote from a protected manual job in this same workflow. Select a successful trusted run and its exact manifest digest. Skip rebuild, archive and draft jobs on promotion. Verify SHA, workflow identity, artifact integrity and both target references again. Serialize promotions and reject conflicting or pre-existing versions. Upload only the reviewed pair. A partial upload leaves the tap unchanged.
7. Confirm actual [repository linkage](https://docs.github.com/en/packages/learn-github-packages/connecting-a-repository-to-a-package), public visibility, meaningful descriptions and versions in GitHub Packages. Require owner approval covering public visibility before making private packages public. Verify anonymous manifest and layer downloads, digest equality and unauthenticated ordinary installs from an isolated tap with the proposed blocks. A private or unlinked package blocks rollout. Show Packages in About only once in use.
8. After separate commit approval, update both live formulas together with the verified source pins, version, root URL and generated platform hashes. Keep the source recipe and the existing archive distribution. Recheck ordinary installation from the public tap with no cached bottles or credentials. Record the status separately from stable tag, draft review and GitHub Release authorization. A live tap update exposes the version before release publication. Coordinate that window with the owner.

**Metadata and permissions**

Homebrew 7.0.20 `Library/Homebrew/github_packages.rb` in preupload_check adds a homebrew- prefix, and build_image constructs a formula blob URL. For this nonstandard tap that can point to nashabanov/homebrew-moth. Test the pinned uploader against a local OCI layout first. Use native tooling where it preserves correct metadata. Otherwise adapt the staged OCI index annotations before hashing and copy the verified layout with Homebrew's release-only skopeo utility. Keep layer bytes and Homebrew descriptors unchanged. Require source https://github.com/nashabanov/moth, title, formula description, MIT, version 0.1.1, reviewed revision and platform. Distinguish the tap revision from the program revision in the manifest. Verify the resulting package page independently. If tooling cannot preserve both metadata and pourability, block promotion for review.

| Context | Permission boundary |
| --- | --- |
| Build, candidate, tag, pull request and local checks | Read contents only and use Actions artifact transfer. No package writes or registry credentials. Preserve existing CLI draft job's isolated contents write permission. |
| Approved promotion only | Trusted default-branch workflow with an owner-reviewed protected environment, restricted refs and explicit run/digest inputs. Limit GITHUB_TOKEN to contents read, actions read for prior artifacts and packages write. Supply credentials only to the upload step. No PAT, delete, repository write or registry credentials for builds. Do not execute downloaded code in this job. Block upload if effective approval controls or repository access are missing. |
| Owner | Configure environment reviewers and package access, confirm repository association and approve visibility changes separately. Check existing namespace ownership. No implicit grant through a tag or merge. |
| Consumer | Public anonymous read with normal Homebrew. No login, token or Rust for a matching pour. |

See [GHCR authentication and permissions](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry). Do not rely on public repository visibility to imply public package visibility.

**Rollback**

Before a tap update, stop on a partial upload, preserve evidence and leave current installs untouched. After rollout, revert the affected bottle blocks through an approved tap change to force the same verified source recipe. If the source itself is bad, restore the previous coordinated formula revisions. Explain the build prerequisites and CLI archive alternative. Homebrew will not automatically downgrade installed clients. Quit the menu, stop the daemon with its matching client, preserve profiles, reinstall a verified pair and repeat setup if enrolled. Verify the helper, signature, connection and teardown. Retain prior artifacts and registry digests. Never delete or overwrite a published version as rollback. Corrected bottles require a new rebuild number, fresh verification and approval.

### Manual GitHub settings checklist — owner approval only

Read-only repository API on 2026-12-26 showed public visibility, empty description and topics, no homepage or Pages, Issues and Projects enabled, Wiki and Discussions disabled. Sidebar visibility and actual project use require owner inspection.

- [ ] Set About to “An Xray client for macOS with a terminal dashboard, menu bar and system tunnel.”
- [ ] Replace topics with exactly `macos`, `rust`, `xray`, `vless`, `proxy`. Leave website blank.
- [ ] Keep Issues on and Releases visible. Keep Packages hidden until verified GHCR bottles are public, then show the two linked packages.
- [ ] Confirm Projects is unused before disabling it. Keep Wiki and Discussions off. Review the signed-out sidebar for empty sections. Do not delete content.

### Release copy for review

Use `docs/release-notes.md` as the editorial source, preserving the 0.1.0 record. Adapt only verified statements. Replace links with tag-pinned URLs and insert the verified draft digest only at an authorized publication review.

> **What changed** — The dashboard and menu show retained verification times without running new checks. Moth can find the separately installed Xray dependency without a shell export. Existing PATH selection still takes priority.
>
> **Install or upgrade** — Follow the [installation guide](../../../../docs/installation.md). Quit the menu, stop the daemon with the old client and upgrade installed formulas together. Repeat tunnel setup if enrolled.
>
> **Downloads** — Use Homebrew or explicitly request a source build with `--build-from-source`. For a standalone CLI choose `moth-0.1.1-macos-arm64.tar.gz` and its matching `.sha256`. Verify before extraction. Keep the CLI and helper together. Install the optional menu via Homebrew. GitHub source archives require a build.
>
> **Requirements** — Apple silicon, macOS and Xray 26.11.9. Archive and source users supply Xray separately. System tunnels require dual-stack connectivity.
>
> **Limits** — No automatic reconnection or guarantee of continuous isolation during route changes. Link the tested builds and remaining unverified scenarios.

## Risks / Trade-offs

PATH precedence can expose an incompatible earlier installation. Explain correction rather than silently switching engines. The 0.1.0-only physical exemption in `openspec/specs/macos-platform-acceptance/spec.md` has expired for this candidate. Missing mandatory evidence blocks qualification. See [verification](tasks.md). No waiver is proposed.

## Migration Plan

Stage both client formulas against one reviewed source revision. Keep their live 0.1.0 pins until a coordinated distribution decision. Test replacement and rollback in an isolated prefix with saved profiles. Stop the old daemon with its matching CLI before replacement, keep the old matched pair and repeat setup when enrolled. Restore that pair and dependency if checks fail. No profile migration, automatic service changes, tag or publication.
