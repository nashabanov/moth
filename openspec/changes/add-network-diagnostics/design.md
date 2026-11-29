# Design

## Context

Repository assessment at `94d772d`, macOS 27.0.1 (26A434), arm64, installed Xray 26.11.9.

| Existing contract or code | Reuse and constraint |
| --- | --- |
| `connection-profiles`, named catalog and share-link importer | Read the confirmed pinned bytes, working directory and revision once. Release catalog access before starting effects. Never open an editor, follow a stale JSON reference or republish a revision to diagnose it. |
| `connection-lifecycle`, controller, Xray engine | Reuse generation-scoped acquisition/release, bounded preflight, child handles, terminate/wait and readiness attribution. The serving generation waits for child exit. It does not represent a completed diagnostic snapshot. |
| `daemon-control`, `profile-latency`, daemon verification | Admission serializes against switches, stop and outstanding verification. Ping can borrow the active controller, otherwise creates an isolated controller, changes port and retries once. Diagnostics always constructs its own owner outside the daemon endpoint lock and admission mutex. |
| `session-observations`, Xray observations, `connection-logs` | Reuse explicit client construction and fault categories where meaningful. Existing HEAD results collapse transport detail and retained history represents daemon operations. A diagnostic event stream needs attempt identity, body observations and session-local bounded storage. |
| `cli-presentation`, `terminal-dashboard` | Reuse terminal suitability checks, saved-name list, revision confirmation, input handling and terminal restoration. Selecting for diagnosis must return a pin without dispatching activation or launcher bootstrap. |
| `macos-platform-acceptance` and archived crash study | Independent observation of child, listener and files is available in fixtures. SIGKILL of a supervisor has left helpers, children and snapshots behind. Cross-process reclamation by PID or port is unsafe. |
| Concurrent planning | The matrix expansion owns import semantics. Inline selection owns the presentation of unnamed up. Actionable diagnostics owns general human error guidance. System VPN and menu-bar proposals do not supply a prerequisite process or route. |

## Goals / Non-Goals

P0 is a finite local investigation with a replayable result. It remains useful offline, without the daemon or AI. P1 covers watch and recovery intervals, history, JSONL streaming, reference proxy, authenticated SSH, remote logs/service/egress, TCP counters and agent skill. P2 covers capture, independent measurement points, correlated server telemetry, optional server agent and MCP. Automatic bypass, repair, failover, traffic redirection, scanning, cloud collection, subscription changes, engine forks and redesign of other screens are outside scope.

## Decisions

### Workspace and effects

Add one `moth-diagnostics` library for snapshot orchestration, its pure evidence model and analysis, sanitized serialization and bundle renderer. CLI and TUI need the same typed report, and adding probe I/O to core would violate ADR 0005. Production edges: diagnostics → core, xray; tui → diagnostics; root → diagnostics. Root resolves profiles through moth-profiles and supplies pinned input to the coordinator. No reverse adapter edge. Update ADR and scripts/check-workspace.py in the first implementation slice. Keep the existing Tokio, serde, reqwest, tempfile, UUID and URL dependencies where actually used. No probe plugin framework, new IPC, persistent database or frontend package.

A typed diagnostic session ID scopes a local attempt counter and all observation references. One task owns the state and consumes explicit clock, probe, engine and release events. Pure reduction and analysis accept values only. Run one private core controller/runner for the child generation, with a narrow adapter callback for sanitized engine events. The diagnostic coordinator owns that controller until drain. Keep OS handles in the effect that acquires them. Route network and OS measurements through cancellable tasks with bounded output, never block a reducer or renderer on I/O. Publish latest immutable view revisions over a watch channel so a slow renderer can skip frames without losing retained observations.

### Compatibility and topology

Retain the validated outbound subtree and working directory. Build an adapter-private derived config from the pin, changing only the diagnostic inbound and logging. Preserve inbound family, choose an ephemeral loopback port and explicitly exclude the saved port. Use SOCKS5 negotiation/CONNECT for SOCKS input and HTTP CONNECT for HTTP input. Record inapplicable SOCKS stages for HTTP. This preserves meaningful local-protocol coverage. Derived config validation has a narrow trusted logging overlay, separate from public import validation. Never rebuild settings from display metadata or import a second copy of a share link.

| Profile family | Coverage obligation and interpretation limit |
| --- | --- |
| Both protocols, raw/tcp TLS and REALITY | Preserve headerType, default aliases, TLS identity and REALITY parameters. Exercise VLESS encryption=none with/without Vision where admitted and opaque escaped Trojan passwords including UUID-shaped values and default TLS. |
| Both, WS and HTTPUpgrade/TLS | Preserve host and exact decoded path. Verify each transport with its own peer. An independent HTTP upgrade cannot prove the tested session upgraded. |
| Both, gRPC/TLS | Preserve service and authority. Only the labelled request proves payload delivery. |
| Both, XHTTP/TLS and REALITY | Exercise auto, packet-up, stream-up and stream-one. Preserve host, path, mode and actual security. Represent distinct legs only when configured or observed. |
| Across current rows | Preserve SNI, all supported fingerprints, ordered ALPN, certificate pins, REALITY public key, short ID, spider path and defaults. Include legacy vnext/users, servers, flat settings, explicit/omitted raw security accepted in local JSON, IPv4/IPv6 and HTTP/SOCKS inbounds. No forced TLS handshake on plaintext. |
| Expansion: identity, verification | Cover custom VLESS IDs and encryption, additional fingerprints/ALPN, vcn, inline ECH, REALITY pqv on applicable rows. Keep verification intact. Include wrong-peer and rejected-option controls. |
| Expansion: gRPC and WS | Cover gun/multi/guna and gRPC/REALITY where verified, early-data size/header and encoded path with literal path-query controls. |
| Expansion: XHTTP | Cover nested headers, padding, upload size/interval, multiplexing, split download endpoint and its security. Build a branched topology. Independent controls for one leg cannot localize failure of the other. |
| Expansion: raw, plaintext, mKCP, FinalMask | Preserve raw HTTP headers, explicit security=none, mKCP mtu/tti and applicable inline fm. mKCP carries UDP between peers: TCP reachability on that port provides no transport evidence. Legacy KCP seed/header follow the upstream disposition. No security downgrade on retry. |

Use `tests/fixtures/profile_peer.py::cases` and the expansion inventory as common coverage inputs. Include additional exporter settings uncovered by the expansion. Require a decoded-config assertion and a peer observation or negative control per behavior-changing option, plus a diagnose round trip and cleanup per advertised row. If changes land in either order, whichever lands second must run the joined matrix. P0 sign-off against the expanded matrix requires its final dispositions. Engine-rejected, external-resource and pending-peer cases retain the recorded reason. No second diagnostic support allowlist.

Topology nodes represent client environment, owned listener, configured public endpoint, protocol/transport, explicitly known intermediaries/origin, egress and target. Keep edges logical unless explicitly evidenced. A DNS alias, SNI or Host header alone cannot identify a CDN or origin. Keep unknown origin/egress, even after successful E2E. Add role-labelled endpoints and separate optional split-download path without inventing serial stages.

### Ownership, isolation and schedule

Snapshot transitions are preparing → probing → draining → terminal. Local inventory and controls can run alongside engine startup. Only proxy probes wait for attributed readiness. On failure close those dependencies as skipped, run remaining independent work within budget. Pin the attempt ID on every completion, ignore late state updates after cancellation and always settle resources actually acquired.

| Owner | Resources and release |
| --- | --- |
| Xray runner | Private 0700 session directory, exclusive 0600 snapshot, preflight helper, attribution helper, sole child/reaper, pipes and reader tasks. Acquire before reporting success. Run version and config preflight against the exact launch bytes. |
| Child | One ephemeral loopback listener. Port-zero reservation ends before Xray binds. Verify child is live and owns both LISTEN and the negotiated socket using the existing pid-scoped lsof check. Keep a live attributed connection for traffic or attribute each new proxy stream before sending target details. No reuse of an unattributed pooled connection. |
| Coordinator | Per-session task group, socket operations, timers and evidence. Stop admission, cancel probes, close sockets, reap helpers, terminate then kill/wait the owned child, drain readers, remove only owned files and finish analysis. No signalling by lookup, unlinking replacements or automatic system edits. |
| Exporter | Private sibling staging directory and bounded snapshot view. Publish to a new destination with exclusive/no-replace semantics. Remove only staging it created on error. |

Proposed budgets: 45 s for work, including at most four concurrent probes, 3 s for DNS/TCP/banner, 5 s for preflight helpers, 10 s for startup or E2E, one fresh-port retry only after proven collision and release. Allow one E2E repeat on reset/timeout within remaining work time. Reserve 5 s beyond work for bounded drain; track each resource and attempt a bounded cleanup retry in that reserve. A cleanup failure exits operationally with outstanding kinds, sanitized next checks and a partial report. Use a time-budgeted session-local owner with a parent-liveness pipe (private child mode of the same binary) to cover abrupt UI/CLI death: EOF cancels work and that owner reaps its children. Pass the pin privately with a size cap, keep the parent write end out of descendants. Do not turn this into a daemon/service. Verify parent death before/during acquisition. Simultaneous owner death can leave orphans, as documented by the crash study. Never reclaim an ambiguous predecessor. Record only what can be independently verified.

### Probe plan and route controls

| Observation | Effect and evidence boundary |
| --- | --- |
| Local network | Read bounded ordinary-user system state at start and end (scutil --nwi, --dns, --proxy, route -n get per destination, interface flags/addresses). Capture normalized service/family availability, proxy mode and changed facts, discard raw host settings. utun and route interface are indicators only. Short-lived changes between samples may be missed. |
| DNS, IPv4/v6 | Resolve through the OS resolver, preserving family-specific results, errors and scope limitations. Use a cancellable short-lived helper for blocking system resolution so a timed-out lookup cannot delay shutdown. Distinguish configured DNS, resolved data and actual path. |
| Internet controls | Document two independent direct HTTPS controls: existing connectivitycheck.gstatic.com/generate_204 and www.example.com/. Different operators and observed status, TLS and bytes improve interpretation. Never send an arbitrary user target directly as fallback. |
| Remote | Resolve the configured endpoint and separately identified origin. Connect only to their known transport sockets or explicit services. Try bounded ping/ping6 if permitted; a denial is unavailable. Read SSH identification on a supplied SSH endpoint without credentials. Preserve refused, reset, timeout, family, elapsed and error specificity. No default SSH against a CDN. |
| Local proxy | Record engine discovery/version, config admission, preflight, spawn, exit, ownership, local negotiation and CONNECT reply. Keep local acceptance separate from peer authentication and delivered data. |
| Transport | Independently measure applicable ordinary TLS against an explicitly identified TLS endpoint with verification. Label it a control, including any SNI/verification differences. REALITY, Vision, XHTTP, WS, HTTPUpgrade and gRPC use the actual configured Xray for E2E. Client-side events are partial evidence. |
| Destination | Through attributed proxy stream, send a bounded HTTP(S) GET with verified TLS for HTTPS, no redirects or implicit retries. Read up to 4 KiB, retain count and status, discard content. Distinguish headers, nonempty body, legitimate empty response and mid-body failure. Default E2E uses www.example.com/ for body evidence. A response status (including 4xx/5xx) proves response receipt; report application error separately. |

Direct clients explicitly disable discovery of all application proxies. Apply the no_proxy builder setting before adding an explicit diagnostic proxy when using reqwest. Test upper/lower-case HTTP(S)/ALL/NO_PROXY, system settings and redirects with an independent trap. Proxy-side target DNS uses SOCKS domain addressing or HTTP CONNECT authority. Use the same attributed stream through CONNECT and HTTP/TLS (a small stream adapter if required); an earlier lsof check cannot attest a later reqwest socket. No bearer credentials or cross-route fallback. Test both routes with distinct witnesses. OS VPN, split DNS and transparent interception limit path attribution.

Apple's SystemConfiguration framework exposes dynamic-store reads and SCDynamicStoreCopyProxies. The SDK header netinet/tcp.h defines TCP_CONNECTION_INFO, smoothed RTT and retransmit counters. getsockopt needs the caller's socket descriptor; lsof records cannot supply Xray's remote TCP metrics. P0 exposes measured probe elapsed time only. Prefer parsed, bounded read-only commands initially to avoid new unsafe FFI. Document denied or unavailable fields. [Apple System Configuration](https://developer.apple.com/documentation/systemconfiguration)

### Xray signals and analysis

The present runner discards stdout and retains two stderr flags (refusal and bind conflict) after drain. Configure debug/access/DNS output on the disposable instance, drain both pipes concurrently, cap line sizes, normalize before any retention. Store event ID, session ID, receive timestamp/offset, source, severity, normalized category and optional attributable observation ID. Preserve engine timestamp separately when available. Classify known signatures by tested engine version; distinguish unknown text, parse failure, overflow and dropped count. Optional sanitized excerpts are allowlisted. Aggregate Stats or Observatory would require additional configuration and cannot identify one client's phases. P0 has no API listener for them. [Xray log configuration](https://xtls.github.io/en/config/log.html)

Store a directed topology, typed probe and observation IDs, attempt scope, source (OS, own socket, engine, control or origin fixture), route (local/direct/diagnostic), endpoint role/alias, wall start and monotonic offsets. Point events lack duration unless measured. Record passed/failed/degraded/pending/running/unknown/skipped with a reason. Preserve completeness at field, collection and session level. Store observations before deriving findings. Enforce referential integrity when truncating and reserve room for failure and omission evidence.

Pure analysis accepts sanitized observations and versioned rules. Sort by stable session-local IDs, never wall-clock arrival ties or map iteration order. Rule output includes stable code, title, description, confidence, supporting/contradicting IDs, alternative codes and missing-evidence codes. Use confirmed for attributable measured causes, likely/possible/unlikely/inconclusive for hypotheses. Keep alternatives simultaneously; no numeric probabilities.

| Rule family | Sufficient indication and competing explanation |
| --- | --- |
| Local network / DNS resolution | Missing usable route plus independent family/control failures supports a local problem. Direct resolver error establishes that lookup failed. One failed internet control leaves general availability open. |
| Possible DNS interference | Inconsistent answers require comparable independent evidence. Split DNS, caching and CDN steering remain alternatives. Missing comparator is explicit. |
| Local proxy / configuration mismatch | Attributed preflight, bind or negotiation failures locate local failure. Repeated peer rejection may suggest incompatible settings or service fault; generic EOF cannot identify credentials. |
| Endpoint unreachable / possible IP or port filtering | Limit failure to tested endpoint, family and route. Multiple failed controls with working local internet support reachability failure. Another port succeeding contradicts whole-host failure. Service stopped, firewall, route or loss remain possible. |
| Transport / possible protocol filtering / remote service | Require protocol-relevant evidence. Repeated proxy resets plus successful independent controls can suggest filtering; retain remote rejection, mismatch and implementation fault. Missing remote logs and independent-network observations cap certainty. |
| Destination failure | A received HTTP error localizes application response. A failed request alone cannot establish origin failure. Scope success to that destination and attempt. |
| Instability / insufficient evidence | Mixed bounded snapshot attempts establish variation in the measured window. Watch statistics require P1. Report missing prerequisites and conflicting evidence when localization is impossible. |

### Command and presentation

Proposed public grammar: `moth diagnose [PROFILE] [--target HTTP(S)-URL] [--context FILE] [--json] [--export NEW-DIR]`. A small optional read-only TOML context carries origin host, explicit SSH host/port and up to eight individual host/port services. Validate literal hosts/ports, reject ranges, URL userinfo, fragments and unbounded input. It is independent of the catalog. Document target URL privacy and strip path/query from retained data. Bundle always includes HTML, so a format switch has no distinct P0 use. Named plain invocation prints a concise text report. Unnamed interactive launch uses the current picker then enters the workspace. Named JSON/export are unattended; TUI export asks only for destination. Dashboard key `D` opens diagnostics for the confirmed highlight, lowercase d retains disconnect. Empty catalog guides to edit.

Machine schema 1.0 requires schema/rules versions, session ID, aliased profile and endpoint roles, engine version or reason, execution/connection statuses, start/time base, topology, attempts, observations, events, findings, truncation/cleanup. Document additive minor fields, unknown enum handling and incompatible major rejection. JSON stdout is one object for every admitted session including engine not installed. Exit 0 completed regardless of tested outcome, 1 operational/partial/internal or export error, 2 usage, 130 controlled interrupt. Pre-admission failures have no report. Network-probe timeouts completing within schedule are observations. A global deadline marks partial. Publish JSON after drain. External agents consume inert data and may replay offline without AI integration.

Overview first, vertical path, compact header, one pane. Tab/Shift-Tab change views, arrows or j/k move, Enter opens evidence, Esc restores position, / searches or filters, f toggles follow, e exports, r reruns after drain, q exits, Ctrl-C cancels work and leaves partial results available. While running q requests cancel/drain before exit. Live terminal selection uses stable IDs, Unicode display widths and clipped detail areas. Preserve deliberate selection when new evidence arrives. On first opening a finished report prefer attributed failure over failed controls. Trace shows actual overlapping intervals and instant markers. Probes expose route/result filters. Logs expose level/text filters and follow pauses on manual scroll. Terminal guard restores raw mode, cursor and screen on every controlled exit.

Shared colors: background #0D1117, surface #161B22, active #21262D, border #30363D, foreground #C9D1D9, muted #8B949E, passed #3FB950, failed #F85149. Use glyph and text for every state, including distinct Unknown and Skipped labels. Fall back to ANSI or monochrome. Confidence and selection stay neutral. Thin dividers, one workspace, no KPI cards, gradients or animated decoration. HTML uses system sans and monospace. Findings is the initial tab; timeline, probes and logs share one detail pane. Links navigate by ID. Desktop path is horizontal, compact path vertical. Wrap untrusted strings and scroll wide tables locally.

### Disclosure and export

Build report.json once from allowlisted fields. Use consistent session-scoped aliases for endpoints, destinations and profile name; show protocol, transport, port role, family and relative identity. A local picker can identify the original user-entered name before collection. UUID credentials, public/private key material, pins, passwords, URLs, headers, paths, config bytes and response bodies never enter renderers. Session IDs are freshly generated unrelated identifiers. Normalize or discard ESC/C0/C1, bidi controls and unsafe text before any terminal or stderr sink. Unrecognized logs are counted without retaining raw text. Mark retained normalized excerpts, excluded and truncated sources explicitly.

Export report.json, report.html and a short derived summary.md. No duplicate network/probe dumps or raw xray.log. Proposed retention: 4 KiB per input line, 2,000 retained events, 2 MiB canonical JSON, 4 MiB HTML; cap inputs, links and summary independently, report dropped counts. Keep staging and exports private (0700/0600) and avoid following symlinks. Embed canonical UTF-8 JSON as base64 in an inert data element. Static inline script decodes it; all diagnostic strings go through textContent or equivalent inert DOM properties. No dynamic markup, eval, external URLs or resources. A hash-based CSP allows only the fixed script/style; default-src, connect-src, object-src, base-uri and form-action none. Export JSON uses the original decoded bytes in a local Blob. Plain HTML on file://, no Node build pipeline. Use a browser test driver in development only and observe actual resource requests. The named HTML mockup was absent from this checkout; baseline layouts and palette are the visual reference.

## Risks / Trade-offs

Port reassignment, terminal loss and partial cleanup require independent witnesses. Keep per-stream ownership tests, parent-death tests and a foreign-listener sentinel. TUN indicators and log wording depend on platform/build. Report limitations as structured data. Public controls can fail independently or receive a different route than the proxy; disclose destinations and never infer universal internet failure. Untrusted bytes must be sanitized before any live UI, log or export sink. A bounded deadline cannot guarantee release after kernel failure or simultaneous hard kill.

## Migration Plan

Deliver internal model and fixtures, isolated runner, controls and rules, then CLI, TUI and HTML under one P0 sign-off. Read existing pins without schema migration. Keep diagnose out of published help until its P0 contract passes. Rollback removes the additive entry points; existing catalogs, daemon IPC and saved JSON exports remain independent. Coordinate public CLI inventory and expanded profile fixtures with the corresponding concurrent changes before archive.

## Open Questions

Which additional log signatures reliably discriminate protocol failure on the pinned build once negative controls are run? Which optional ordinary-user ICMP and scoped-route observations survive each supported macOS environment? Record measured answers and omit unsupported signals. Neither affects eligibility of a supported profile for diagnosis.

## Preparation evidence

Five loopback sessions exercised the installed engine's client output and independent origin delivery. The sample records the observed vocabulary, the limits of correlation and the reproduction command. [Research results](research/results.md)
