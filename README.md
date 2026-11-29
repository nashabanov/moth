# Moth

Moth supervises one local Xray session per user on macOS. Install Xray 26.11.9 on PATH, then run these commands from independent shells.

```sh
cargo run --locked -- up --config /path/to/config.json
cargo run --locked -- status
cargo run --locked -- status --json
cargo run --locked -- down
```

The first valid `up` starts a detached user daemon on demand. The command exits when the owned Xray listener passes the local protocol check and the daemon verifies listener and connection ownership. Closing the terminal leaves the session running. Scripts migrating from foreground mode should call `moth down` explicitly. Down waits for cleanup and leaves the daemon available. Login registration is outside the MVP.

`status --json` prints one versioned snapshot. For example, a freshly started daemon with no session reports:

```json
{"version":1,"profile":null,"generation":0,"phase":"disconnected","process":"absent","ready_at_unix_ms":null,"end_to_end":"untested","failure":null,"cleanup_failed":false,"outstanding":[]}
```

A successful status query exits zero, including when the reported phase is `failed`. An unavailable daemon or failed command exits 1 with a diagnostic on stderr. Invalid CLI usage exits 2. After a lost reply, query status before retrying. The readiness timestamp uses Unix milliseconds and refers to local service only.

The daemon uses a private Unix socket under the macOS per-user temporary directory and inherits its initial engine search path from the client that started it. SIGINT or SIGTERM sent to the daemon drains the session and closes the socket. If cleanup fails, inspect the outstanding resources with status and retry down. Forced termination can leave a stale endpoint or child. Moth preserves entries whose ownership it cannot establish.

### Recovering after an interrupted daemon

If the control socket is unreachable, Moth cannot report the proxy state. Inspect the private runtime directory, using the configured `MOTH_RUNTIME_DIR` when set.

```sh
runtime_dir=${MOTH_RUNTIME_DIR:-"$(getconf DARWIN_USER_TEMP_DIR)moth"}
ls -ld "$runtime_dir" "$runtime_dir/control.sock"
lsof -nP -a -U -- "$runtime_dir/control.sock"
```

Check the directory and socket types, owners and permissions. Compare any live socket holder with the Moth daemon you started or with the service owner's records. A filename, executable name, PID or free advisory lock alone cannot establish ownership. If evidence remains inconclusive, leave the entry in place and contact the operator responsible for the service. Once that operator resolves the verified conflict, explicitly retry the original `moth up` command.

If startup reports an occupied proxy port or cannot verify its listener, inspect TCP listeners on the configured port. Substitute your local inbound port for 1080.

```sh
lsof -nP -a -iTCP:1080 -sTCP:LISTEN
```

Compare the loopback address and port with your inbound configuration and confirm which service owns the listener. If ownership is unclear, leave it running and consult the responsible operator. After the owner resolves the conflict, run `moth up --config /path/to/config.json` or `moth up --profile ID` again. From a second shell, run `moth status --json` and confirm that `phase` is `connected` and `ready_at_unix_ms` has a value.

## Configuration

Use one explicit unauthenticated loopback TCP inbound (SOCKS5 or HTTP) and one outbound. For VLESS and Trojan, supported transports include raw TCP, WebSocket, HTTPUpgrade, gRPC and XHTTP. The share-link compatibility table below lists the validated combinations. Import a regular JSON file up to 1 MiB. It supports flat server settings and the single-server Xray forms `vnext/users` and `servers`. The supported stream settings include inline TLS or REALITY client parameters. The schema rejects unknown fields, external file references, custom routing, UDP and additional listeners.

This synthetic Trojan configuration exercises local readiness. Replace the outbound values with your server configuration for actual use.

```json
{
  "inbounds": [
    {"protocol": "socks", "listen": "127.0.0.1", "port": 1080, "settings": {"auth": "noauth"}}
  ],
  "outbounds": [
    {
      "protocol": "trojan",
      "settings": {"address": "example.invalid", "port": 443, "password": "synthetic"},
      "streamSettings": {"network": "raw", "security": "tls", "tlsSettings": {"serverName": "example.invalid"}}
    }
  ]
}
```

For VLESS, use protocol `vless` with server settings such as `{"address":"example.invalid","port":443,"id":"f39b56aa-a622-4a84-8ef0-05d857928227","encryption":"none"}`. Validation and launch use the same private copy of the original bytes and the input file's parent directory. Moth removes the copy during shutdown.

## Profiles and subscriptions

Import a file once, then use the returned ID from any shell. JSON imports retain the exact bytes and original working directory. Keep that directory available for Xray. VLESS links, Trojan links and subscription URLs enter through standard input.

```sh
profile=$(moth profile add --config ./office.json --name Office)
moth up --profile "$profile"
other=$(moth profile import --stdin --name Travel < travel.link)
moth switch --profile "$other"
moth profile list
moth status --json
moth down
moth profile remove "$profile"
```

Use the terminal picker to start, switch or remove a saved profile:

```sh
moth up --pick
moth switch --pick
moth profile remove --pick
```

Enter the number beside the profile's name, source and ID. Press Enter on a blank line to cancel. Removal shows the chosen name and ID again and requires an explicit **y**. If the profile disappears while the picker is open, rerun the picker to select from the current catalog. For scripts, pass a profile ID directly.

Imported links create a SOCKS5 inbound on `127.0.0.1:1080` and print the profile ID. Both schemes require a host and an explicit port. VLESS requires a UUID and explicit `security`. Trojan requires a nonempty password and defaults to TLS. Percent-encode reserved characters in the password and query values. URI fragments are ignored.

```sh
printf '%s\n' 'vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?security=tls&type=tcp' | moth profile import --stdin --name Lab
printf '%s\n' 'trojan://synthetic%40password@example.invalid:443?type=ws&host=edge.example.invalid&path=%2Fsocket' | moth profile import --stdin --name Travel
```

### Share-link compatibility

The 28 protocol, transport, security and mode combinations below, including both Vision variants, were checked with a local Xray peer on macOS 27.0.1 arm64. The fixture preflights the generated config, checks the SOCKS handshake, forwards an HTTP request to an independent loopback origin and verifies listener release. It also checks that Xray rejects the unsupported combinations listed below and that Moth leaves the catalog unchanged after each rejected import. Run it with `cargo test --locked --test profiles local_xray_peers -- --ignored --nocapture`. The baseline is [Xray 26.11.9](https://github.com/XTLS/Xray-core/tree/676eaf66f8f05d4d558ee7a74b4736623d3feeb9). URI references are the [VLESS proposal in Xray discussion 716](https://github.com/XTLS/Xray-core/discussions/716), as read on 2026-11-29, and the [libXray revision 6e33510](https://github.com/XTLS/libXray/tree/6e33510350d18a9b906495ff81ae9eb572144ddd/share) for Trojan conventions.

| `type` | VLESS | Trojan | Transport parameters |
| --- | --- | --- | --- |
| `tcp` or `raw` (default) | TLS, REALITY | TLS, REALITY | `headerType=none` |
| `ws` or `websocket` | TLS | TLS | `host`, `path` |
| `httpupgrade` | TLS | TLS | `host`, `path` |
| `grpc` | TLS | TLS | `serviceName`, `authority` |
| `xhttp` or `splithttp` | TLS, REALITY | TLS, REALITY | `host`, `path`, `mode=auto`, `packet-up`, `stream-up` or `stream-one` |

TLS accepts `sni`, `fp`, comma-separated `alpn` values `h2` and `http/1.1`, and optional comma-separated 64-character hexadecimal certificate SHA-256 pins in `pcs`. TLS verification stays enabled. REALITY accepts `sni`, `fp`, required `pbk`, hexadecimal `sid` and absolute `spx`. Supported fingerprints are `chrome`, `firefox`, `safari`, `edge`, `ios` and `android`. The server address supplies the default SNI, and REALITY defaults to the Chrome fingerprint.

A supplied transport path starts with `/` and defaults to `/` when omitted. XHTTP mode defaults to `auto`. A gRPC link requires `serviceName`. VLESS accepts `encryption=none` and optional `flow=xtls-rprx-vision` with raw TLS or REALITY. Duplicate parameters, including duplicate encoded keys, are rejected.

| Unsupported inputs | Rejection |
| --- | --- |
| WebSocket or HTTPUpgrade with REALITY, removed `http` and `quic` transports | Xray 26.11.9 rejects these combinations. Moth rejects the links during import. |
| gRPC with REALITY, gRPC mode overrides, mKCP, plaintext security, or non-raw Vision | Outside the Moth share-link matrix. |
| TLS verification bypass, TLS ECH or name overrides, REALITY ML-DSA verification, XHTTP `extra`, FinalMask `fm`, external resource settings and other unlisted keys | Moth rejects the URI fields before publication. |

### Subscriptions

```sh
source_id=$(moth subscription add --stdin --name Provider < provider.url)
moth subscription refresh "$source_id"
moth subscription list
moth profile list
moth subscription remove "$source_id"
```

Use the provider's HTTPS raw subscription URL. Each explicit refresh reads a plain or standard Base64 list, with a 15-second deadline, a 2 MiB response limit and at most 1,000 entries. Redirects fail. Recognized unsupported protocols are counted and skipped. Each revision can mix VLESS and Trojan entries. A malformed supported entry rejects the whole update. Equivalent connections keep their IDs across reordering, renaming and duplicate entries. A credential change creates a new ID. Removing a source also removes its members. A running generation retains its captured revision until stopped or switched.

The catalog at `~/Library/Application Support/Moth/catalog.toml` contains plaintext credentials and subscription URLs. The directory is owner-only (0700), the catalog and writer lock are owner-only (0600). Writers publish complete revisions by atomic replacement. Lists show user-provided or generated labels, opaque IDs and source membership. Catalogs that record input origin require a Moth client with session identity support. That client can read catalogs created before origin was recorded.

At a terminal, lists show the name first and align the columns when they fit. Narrow terminals show the name and full ID on separate lines. Redirected lists keep their tab-separated fields with no header. The fields are ID, name and source for profiles, and ID and name for subscriptions. The add and import commands print one bare ID for shell capture.

Switch checks the candidate while the old session is ready, then drains the old process and launches the validated candidate. Traffic can pause during this handoff. If candidate startup fails after drain, inspect `moth status --json` and explicitly run `moth up --profile ID` to recover. A failed cleanup requires `moth down`. Closing the requesting shell leaves an accepted switch running. An explicit down cancels a pending switch and joins cleanup.

Config-file commands continue to use IPC v1. Profile requests that carry input origin require a daemon with session identity support. To upgrade a running older daemon, run `moth down`, send SIGTERM to that user's Moth daemon and wait for its socket to close. The next up starts the installed version. JSON status includes a nullable `profile` with the generation's ID and revision.

## HTTP proxy and session observations

To use an HTTP proxy, set the single inbound in a file or saved JSON profile to `{"protocol":"http","listen":"127.0.0.1","port":8080}`. Xray supports absolute-form HTTP requests and CONNECT for HTTPS. At startup Moth attributes the listener and accepted socket to the live child, sends a local `OPTIONS *` challenge and checks the expected rejection. This works with the remote peer offline. Profiles imported from share links use SOCKS5.

```sh
moth up --config http-client.json
moth status
moth check --origin https://example.org
moth observe
moth observe --json
moth tui
```

`check` sends one HEAD request through the active proxy, resolves the destination through the proxy and verifies TLS. Supply an HTTPS host with an optional port. A 2xx response records elapsed milliseconds from the start of the proxy request until response headers arrive. Redirects, connection failures and the ten-second total timeout produce a failed observation and a nonzero exit. One check can run at a time. Losing the client leaves an accepted check running. Down or replacement cancels the old generation's check.

`observe` reads the latest generation snapshot, including local protocol, the last check result and timestamp, current check progress, and timestamped traffic. The human-readable view leads with the session phase and the saved profile's name or ID when available. It shows local proxy readiness, the last check's outcome and age, process traffic in binary units, and cleanup instructions when needed. Exported JSON retains exact timestamps. If the client clock cannot determine an age, the human-readable view shows the observation time in milliseconds since the Unix epoch. Set `NO_COLOR=1` to disable CLI color. A new check can be in progress while the previous result remains visible. A failed check describes that request while local readiness stays separate. Both `check` and `observe` accept `--json`. A completed check writes its snapshot to stdout. On failure, the diagnostic goes to stderr and the command exits with status 1. Run an explicit check when you want fresh evidence after the path recovers.

Snapshot version 3 requires a compatible daemon. Older snapshots may omit check progress, captured identity and the preceding traffic sample. The dashboard shows unknown where it cannot establish those details. The legacy `status --json` reply keeps version 1. Observe and check contact a running daemon. Neither command includes the destination in its output.

Traffic shows bytes received and sent across the Xray process's currently observable sockets. It includes loopback traffic and protocol overhead. On macOS the daemon samples nettop at up to one sample per second. A missing row produces null byte counts. A decrease, missing row or reappearance sets `discontinuity` on that sample. Closing a socket can lower either count. Sampling begins anew for each generation.

The session panel in `moth tui` shows the active generation's local inbound protocol, outbound protocol, transport, security and input origin. It distinguishes JSON, manually imported share links and subscriptions. Selecting another row or deleting the running profile leaves the captured identity visible. Older manual profiles may show an unknown input origin. The latest destination check remains visible with its age when available, alongside local readiness.

The activity label uses the last two complete, continuous samples from the ready generation, both within three seconds. Green **Active** means both byte counts increased. Amber **Sending**, **Receiving** and **Idle** indicate an increase in one direction or unchanged counts. Missing, stale or reset counters produce gray **Activity unknown** until comparable samples arrive. Disconnected is gray, startup and shutdown are amber, and lifecycle or cleanup failures are red with recovery guidance.

In `moth tui`, use the arrow keys to select a saved profile, Enter to start or switch, **d** to stop, and **x** to remove the highlighted profile. The removal prompt shows the name and ID. Press **y** to confirm or Enter or Escape to cancel. Subscription-managed profiles require removal through their owning subscription. Removing a saved profile leaves its running session active. **q**, Escape or Ctrl-C closes the dashboard and restores the terminal. Other clients and the daemon can continue using the session. Opening the dashboard reads local state without probing any remote origin.

## Terminal client preferences

Moth looks for `settings.toml` beside `catalog.toml`, normally in `~/Library/Application Support/Moth`. An absent default file uses built-in settings. Pass `--settings PATH` to read another file, for example `moth --settings ./settings.toml tui`. Moth reports an error for a missing explicit file or invalid settings before running the command.

```toml
[connection]
link = "vless://01234567-89ab-4def-8123-456789abcdef@example.invalid:443?type=tcp&security=tls"

[session]
fields = ["protocol", "traffic"]

[keys]
stop = "s"
```

The sample link uses a synthetic credential. Replace it with a supported share link and use `chmod 600 settings.toml` to restrict access to the file. Bare `moth up` starts the configured link as an unsaved session. `moth up --profile ID` and `moth up --config PATH` select their explicit inputs. Use `moth up --pick` to choose a saved profile even when a default link exists. Reading settings leaves the session and catalog untouched.

The optional field groups are `protocol`, `source`, `transport`, `security`, `inbound`, `traffic` and `last-check`. Omit `fields` to show all groups, or set `fields = []` to show status, readiness and errors only.

Key action names are `up`, `down`, `activate`, `stop`, `quit`, `ping-tcp`, `ping-icmp`, `ping-proxy` and `remove`. Bind an action to a printable ASCII character, `Up`, `Down`, `Left`, `Right`, `Enter`, `Escape`, `Tab`, `Space` or a `Ctrl-` letter chord. Terminals send Ctrl-H, Ctrl-I, Ctrl-J and Ctrl-M as other keys, so use the named keys where applicable. Each effective binding must be unique. Ctrl-C always exits. Escape also exits when `quit` uses its default.

## Profile latency

Find the saved profile ID with `moth profile list` and assign it to `profile`.

```sh
moth ping --profile "$profile" --method tcp
moth ping --profile "$profile" --method icmp
moth ping --profile "$profile" --method proxy --origin https://example.org
```

TCP is the default. It measures connection setup to the saved outbound host and port. ICMP measures one echo round trip to the resolved host and may require system permission. Direct probes have ten seconds including DNS and leave the current session in place. A direct result can reflect the latency to a CDN edge.

Via-proxy ping needs the selected profile revision connected and an explicit HTTPS origin. It uses the same TLS-verified HEAD request as `moth check`. A successful ping reports its method, elapsed milliseconds and completion time in Unix milliseconds. A failed ping reports its method and cause and exits with a nonzero status.

In the dashboard, use **t** for TCP, **i** for ICMP or **p** to enter the HTTPS origin for a via-proxy ping of the highlighted profile. Enter submits the origin and Escape closes the prompt. Results stay with the measured profile revision. Each client runs one measurement at a time and cancels outstanding direct work when exiting.

## Verification

Run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`. The macOS baseline uses a synthetic Python 3 engine, loopback sockets and the system lsof. The HTTPS fixture uses OpenSSL and an ephemeral test root. Run the installed-engine suite with `cargo test --locked -- --ignored` on a machine with Python 3.11+, curl and loopback port 1080 available. The transport suite validates generated configs, negotiates SOCKS, sends an HTTP request through a local Xray peer, then checks listener release. Both VLESS and Trojan passed validation, local negotiation, socket attribution and teardown on macOS 27.0.1 arm64 with Xray 26.11.9.

The pseudo-terminal profile workflow uses a synthetic Trojan engine and local sockets. It exercises the CLI pickers, dashboard removal and navigation between imported VLESS profiles. It checks that the running identity, local readiness and failed destination check stay visible after catalog removal.

The installed-engine dashboard workflow exercises HTTP forwarding, HTTPS CONNECT, TLS verification, cancellation and socket byte sampling against a controlled peer. It runs the TUI in a pseudo-terminal alongside an independent CLI and checks terminal settings, listener release, daemon exit and private snapshot removal.

The opt-in recovery fixtures use a locally built binary and private loopback resources.

```sh
python3 openspec/changes/archive/2026-11-28-macos-crash-recovery/experiment/run.py --binary target/debug/moth --verify-recovery
python3 openspec/changes/archive/2026-11-28-macos-sleep-network-changes/origin-failures/run.py target/debug/moth --verify-progress
python3 openspec/changes/archive/2026-11-28-macos-sleep-network-changes/client-lifecycle/run.py target/debug/moth --verify-progress
```

The project declares the Rust toolchain in mise.toml. See the [product baseline](docs/baseline.md), [decision records](docs/adr), [foreground connection proposal](openspec/changes/archive/2026-11-28-foreground-connection/proposal.md) and [research plan](docs/research.md).
