# First-release surface inventory

Reviewed against the Clap definitions in src/main.rs and src/profile_cli.rs, src/settings.rs, src/presentation.rs, crates/moth-tui/src, the README, fixtures in tests/ and all ten current capability specifications. “Defer” carries no release commitment.

| Current surface | Decision | First-release disposition |
| --- | --- | --- |
| Required root subcommand, explicit tui | Simplify | Bare moth opens list on a terminal. Remove tui. |
| Help, usage, version | Keep | Standard help and version terminate before opening profiles or IPC. Enable the version flag in Clap. |
| profile add --config PATH --name, import --stdin --name | Remove | One editor with named file or url tables. |
| profile list, tab-separated ID/name/source, bare ID on import | Remove | Names in selector and TUI. Existing scripts must choose names. |
| profile remove ID, remove --pick, numbered input, blank-line cancel, y confirmation, TUI x/y | Remove | Delete the table in the editor and save. |
| up --config, up --profile UUID, up --pick, bare up with connection.link | Simplify | up NAME or keyboard selector. Drop raw, default and flag inputs. |
| switch --profile, switch --pick | Remove | Explicit activation of another target uses serialized switch. |
| subscription add --stdin --name, list, refresh ID, remove ID, provider membership and 3x-ui feeds | Defer | Remove commands, fetching and reconciliation. Retain legacy data. |
| status, status --json, down | Keep | Captured name and endpoint for humans. Keep versioned script evidence and cleanup guidance. |
| observe [--json], check --origin [--json] | Remove | Status and named ping cover the user questions. Retire observation snapshots as public commands. |
| ping --profile --method tcp/icmp/proxy, --origin, ICMP permission, DNS helper | Simplify | One HTTPS check by name. Remove direct probes, modes, origin entry and helper when unused. |
| --settings PATH, settings.toml, connection.link | Remove | Old files preserved, ignored. Every activation pins a saved name. |
| session.fields and protocol/source/transport/security/inbound/traffic/last-check visibility switches | Remove | One fixed profile list with status, endpoint and dated verification. |
| keys.up/down/activate/stop/quit/ping-tcp/ping-icmp/ping-proxy/remove | Remove | Fixed contextual hints, no chord parser or override table. |
| Up/Down, Enter, d, q, Escape, Ctrl-C | Simplify | Preserve navigation, activation, stop and exit, with explicit context for cancel/back. |
| t/i/p and origin prompt, Enter/Escape in removal prompt | Remove | p verifies directly. Search and logs are the only in-app secondary contexts. |
| Session phase, daemon availability, local readiness, failure, cleanup guidance | Keep | Plain text, captured active name and actual endpoint. |
| Profile/source IDs, revision, generation, outstanding kinds, raw timestamps, process state, internal fault enums | Simplify | Hide identifiers/ledger in primary UI. Keep machine status and safe log correlation. Display readable time and actionable failure. |
| Protocol, source (manual/JSON/subscription), transport, security | Remove | Drop primary identity field groups. Show local proxy scheme with endpoint. |
| Previous check, pending state, elapsed time, age, unknown observation | Keep | Revision-specific history, always disclose origin, preserve uncertainty. |
| Byte totals, RX/TX, discontinuity, Active/Sending/Receiving/Idle/Unknown traffic colors, nettop polling | Remove | Local readiness and explicit destination test. Fixture-only metrics for deferred research. |
| Wide/narrow tables, dashboard boxes, colors, dynamic legend | Simplify | One adaptive list, text markers, native colors, contextual keys. Honor NO_COLOR and TERM. |
| Checked SOCKS5/HTTP inbound, VLESS/Trojan matrix, external Xray on PATH | Keep | File input and URL validation use existing supported schema/version gates. |
| MOTH_RUNTIME_DIR, MOTH_CATALOG_DIR | Keep | Existing trusted-path discovery and fixture isolation. No new settings UI. |
| __daemon and __resolve | Simplify | Daemon bootstrap stays private. Remove resolver helper with direct probes. |
| Automatic health checks, fastest-server selection/failover, general telemetry, traffic dashboards | Defer | No automatic probes, scheduling or routing choices. |
| TUN, system routing/DNS, managed downloads, GUI, generic engines | Defer | Outside release. Preserve existing platform research and ADRs. |

The lifecycle specification still governs low-level Up conflicts, readiness and cleanup. Named activation chooses the existing low-level operation under daemon admission. The macOS acceptance spec governs future experiments, including independently observed traffic evidence. It does not require shipping a traffic dashboard.
