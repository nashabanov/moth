# Implementation tasks after proposal approval

For each behavior below, write and run one failing observable contract first. Make it pass, then refactor with the suite green. Keep privileged and installed-engine trials separate from routine tests.

## 1. Establish the model and matrix

- [ ] 1.1 Add the diagnostics member, permitted edges, ADR and workspace check. Build typed IDs, execution/connection/stage/confidence states, topology edges, attempts, timed observations, event provenance and bounded retention. Test partial, missing, coincident and late events with explicit clocks.
- [ ] 1.2 Share the profile fixture inventory across connection and diagnosis. Enumerate the 28 current cases and every row/option in the expansion design including later inventory discoveries, old JSON pins, IPv4/IPv6, HTTP/SOCKS and flat/nested forms. Track verified, excluded and pending dispositions against the pinned engine. Fail coverage when a published row lacks a diagnostic case.
- [ ] 1.3 Derive private runtime inputs from pins. Assert unchanged outbound/settings, working directory and catalog, distinct listener and narrow logging overlay. Test explicit plaintext and wrong credentials/verification without fallback. Build dynamic topology for split upload/download, CDN, explicit and unknown origin and UDP peer legs.

## 2. Own and drain a snapshot

- [ ] 2.1 Drive a pure lifecycle reducer with startup, readiness, conflicting bind, child exit, cancellation races, deadline and cleanup failure. Implement foreground coordinator and private per-snapshot owner with bounded communication, parent EOF, per-attempt identity and terminal ledger.
- [ ] 2.2 Reuse checked preflight, ownership attribution, cancellation, terminate/reap and release. Test port theft before bind and between readiness and request, replacement files, two simultaneous snapshots, same active profile and an unrelated same-user proxy. Assert decoy receives no target data, remains reachable and cannot be signalled.
- [ ] 2.3 Interrupt at every acquisition and on CLI death; verify private file permissions, abandoned helper/reader handling, drain budget, bounded retry and partial reports. Independently inventory children, listeners, snapshots and unaffected primary requests. Document simultaneous owner-death limitations.

## 3. Collect evidence

- [ ] 3.1 Implement bounded ordinary-user OS inventory, family-aware DNS, route lookup and before/after network sampling with permission-denied and unavailable fixtures. Verify cancellation of blocking helpers.
- [ ] 3.2 Implement explicitly routed controls, optional ICMP, SSH identification, selected TCP ports and applicable TLS. Test DNS failure, v4/v6 differences, refusal/reset/timeout, successful SSH with broken proxy, unknown CDN origin and mKCP control applicability.
- [ ] 3.3 Implement attributed SOCKS/HTTP negotiation, CONNECT reply, verified HTTP(S) request and bounded body read. Test empty/partial body, HTTP errors, date/elapsed capture and one cancelled retry. Inject local control origins; assert no fallback or implicit DNS/proxy route under contradictory environment or system settings.
- [ ] 3.4 Capture sanitized lifecycle/debug/access/DNS evidence from both engine streams. Test known, unknown, malformed, truncated and non-attributable events. With synthetic peers, capture positive and negative controls across each published transport/security family, including split-leg and REALITY mismatch where supported. Advertise only reproducible signals.

## 4. Explain and serialize

- [ ] 4.1 Cover every hypothesis in the design rule table with positive, contradicting and missing-evidence fixtures. Include repeated resets with successful SSH/TCP, failed single internet control, unobservable origin and destination application error. Verify replay stability and evidence reference integrity.
- [ ] 4.2 Publish schema 1.0 and rules version, code catalogs, confidence semantics, omission reasons and sample synthetic complete/partial reports. Run contract and round-trip tests. Test secret aliases, UUID/password/key material, nested headers, URL/query, ESC/OSC, bidi, invalid bytes and output caps across all sinks.

## 5. Expose the snapshot

- [ ] 5.1 Add diagnose dispatch, non-activating confirmed selection, target/context validation, named text and JSON modes, stderr progress and documented exit semantics. Test no-TTY, invalid invocation, offline/failed target, export error, interrupt before/after admission and absence of daemon bootstrap or primary history effects.
- [ ] 5.2 Add explicit dashboard action and focused Overview, Trace, Probes and Logs. Test keyboard flow from finding to evidence and back, wide/narrow layouts, monochrome, overlapping intervals, search/filter/follow, stable live selection, cancel, export, rerun and terminal restoration with render and PTY fixtures.
- [ ] 5.3 Implement private atomic bundle publication, derived Markdown and static self-contained HTML with inert embedding, CSP and caps. Test existing destinations, symlinks, interrupted export, partial/truncated reports and JSON byte parity with browser export.
- [ ] 5.4 Run file-URL browser tests using a development-only WebDriver harness with network observation/denial. Exercise desktop/phone path and pane, keyboard selection, evidence links, timeline, filters, malicious strings and JSON download. Assert zero remote requests, no injected execution, no page-level overflow and matching findings in all renderers.

## 6. Accept and document

- [ ] 6.1 Run the complete joined matrix against matching peers through normal diagnose entry points. Record decoded settings, independent labelled origin delivery, applicable negative controls and release per row. Reconcile results with expand-vless-trojan-matrix before claiming expanded coverage.
- [ ] 6.2 Execute gated platform acceptance scenarios in the diagnostics delta. Record environment, failure trigger, command, independent witness and cleanup. Keep third-party/VPN coexistence and unavailable rigs explicitly unverified until measured.
- [ ] 6.3 Document commands, TOML context example, every default control destination/route, privacy boundaries, timing limits, output/exit codes, agent consumption and offline replay, visual states, limitations and P1/P2 deferrals.
- [ ] 6.4 Run cargo fmt --check, cargo build --locked, cargo test --locked and python3 scripts/check-workspace.py. Run installed-engine and browser suites separately, verify existing up/ping/dashboard/status/IPC behavior and validate the reconciled OpenSpec change strictly before archive.
