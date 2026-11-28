# Moth

Moth supervises one local Xray session per user on macOS. Install Xray 26.11.9 on PATH, then run these commands from independent shells.

```sh
cargo run --locked -- up --config /path/to/config.json
cargo run --locked -- status
cargo run --locked -- status --json
cargo run --locked -- down
```

The first valid `up` starts a detached user daemon on demand. The command exits when the owned Xray listener completes a local SOCKS5 no-auth handshake and socket ownership is verified. Closing the terminal leaves the session running. Scripts migrating from foreground mode should call `moth down` explicitly. Down waits for cleanup and leaves the daemon available. Login registration is outside the MVP.

`status --json` prints one versioned snapshot. For example, a freshly started daemon with no session reports:

```json
{"version":1,"profile":null,"generation":0,"phase":"disconnected","process":"absent","ready_at_unix_ms":null,"end_to_end":"untested","failure":null,"cleanup_failed":false,"outstanding":[]}
```

A successful status query exits zero, including when the reported phase is `failed`. An unavailable daemon or failed command exits 1 with a diagnostic on stderr. Invalid CLI usage exits 2. After a lost reply, query status before retrying. The readiness timestamp uses Unix milliseconds and refers to local service only.

The daemon uses a private Unix socket under the macOS per-user temporary directory and inherits its initial engine search path from the client that started it. SIGINT or SIGTERM sent to the daemon drains the session and closes the socket. If cleanup fails, inspect the outstanding resources with status and retry down. Forced termination can leave a stale endpoint or child. Moth preserves entries whose ownership it cannot establish.

## Configuration

Use one explicit loopback TCP SOCKS inbound and one outbound. Moth accepts raw TCP for VLESS and Trojan, plus VLESS over XHTTP/TLS in packet-up mode. Import a regular JSON file up to 1 MiB. It supports flat server settings and the single-server Xray forms `vnext/users` and `servers`. The supported stream settings include inline TLS or REALITY client parameters. The schema rejects unknown fields, external file references, custom routing, UDP and additional listeners.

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

Import a file once, then use the returned ID from any shell. JSON imports retain the exact bytes and original working directory. Keep that directory available for Xray. VLESS links and subscription URLs enter through standard input.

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

Generated links use SOCKS5 on `127.0.0.1:1080`. Supply a VLESS UUID, host, explicit port and security mode. Raw TCP accepts TLS or REALITY. REALITY requires `pbk` and supports `sid`, `spx` and optional `flow=xtls-rprx-vision`. XHTTP requires TLS, `host`, an absolute `path` and `mode=packet-up`. TLS supports SNI, fingerprint, ALPN and an optional 64-character hexadecimal peer certificate SHA-256 pin in `pcs`. Unknown or duplicate parameters fail import.

```sh
source_id=$(moth subscription add --stdin --name Provider < provider.url)
moth subscription refresh "$source_id"
moth subscription list
moth profile list
moth subscription remove "$source_id"
```

Use the provider's HTTPS raw subscription URL. Each explicit refresh reads a plain or standard Base64 list, with a 15-second deadline, a 2 MiB response limit and at most 1,000 entries. Redirects fail. Recognized unsupported protocols are counted and skipped. A malformed VLESS entry rejects the whole update. Equivalent connections keep their IDs across reordering, renaming and duplicate entries. A credential change creates a new ID. Removing a source also removes its members. A running generation retains its captured revision until stopped or switched.

The catalog at `~/Library/Application Support/Moth/catalog.toml` contains plaintext credentials and subscription URLs. The directory is owner-only (0700), the catalog and writer lock are owner-only (0600). Writers publish complete revisions by atomic replacement. Lists show user-provided or generated labels, opaque IDs and source membership.

Switch checks the candidate while the old session is ready, then drains the old process and launches the validated candidate. Traffic can pause during this handoff. If candidate startup fails after drain, inspect `moth status --json` and explicitly run `moth up --profile ID` to recover. A failed cleanup requires `moth down`. Closing the requesting shell leaves an accepted switch running. An explicit down cancels a pending switch and joins cleanup.

Config-file commands continue to use IPC v1. New profile requests require a compatible daemon. To upgrade a running older daemon, run `moth down`, send SIGTERM to that user's Moth daemon and wait for its socket to close. The next up starts the installed version. JSON status includes a nullable `profile` with the generation's ID and revision.

## Verification

Run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`. The macOS baseline uses a synthetic Python 3 engine, loopback sockets and the system lsof. The HTTPS fixture uses OpenSSL and an ephemeral test root. Run the installed-engine suite with `cargo test --locked -- --ignored` on a machine with Python 3.11+, curl and loopback port 1080 available. The transport suite validates generated configs, negotiates SOCKS, sends an HTTP request through a local Xray peer, then checks listener release. Both VLESS and Trojan passed validation, local negotiation, socket attribution and teardown on macOS 27.0.1 arm64 with Xray 26.11.9.

The project declares the Rust toolchain in mise.toml. See the [product baseline](docs/baseline.md), [decision records](docs/adr), [foreground connection proposal](openspec/changes/archive/2026-11-28-foreground-connection/proposal.md) and [research plan](docs/research.md).
