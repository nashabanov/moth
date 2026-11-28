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
{"version":1,"generation":0,"phase":"disconnected","process":"absent","ready_at_unix_ms":null,"end_to_end":"untested","failure":null,"cleanup_failed":false,"outstanding":[]}
```

A successful status query exits zero, including when the reported phase is `failed`. An unavailable daemon or failed command exits 1 with a diagnostic on stderr. Invalid CLI usage exits 2. After a lost reply, query status before retrying. The readiness timestamp uses Unix milliseconds and refers to local service only.

The daemon uses a private Unix socket under the macOS per-user temporary directory and inherits its initial engine search path from the client that started it. SIGINT or SIGTERM sent to the daemon drains the session and closes the socket. If cleanup fails, inspect the outstanding resources with status and retry down. Forced termination can leave a stale endpoint or child. Moth preserves entries whose ownership it cannot establish.

## Configuration

Use one explicit loopback TCP SOCKS inbound and one VLESS or Trojan outbound over raw TCP. The first slice accepts a regular JSON file up to 1 MiB. It supports flat server settings and the single-server Xray forms `vnext/users` and `servers`. The supported stream settings include inline TLS or REALITY client parameters. The schema rejects unknown fields, external file references, custom routing, UDP and additional listeners.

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

## Verification

Run `cargo fmt --check`, `cargo build --locked` and `cargo test --locked`. The macOS baseline uses a synthetic Python 3 engine, loopback sockets and the system lsof. Run the installed-engine suite separately with `cargo test --locked --test foreground real_engine_contract -- --ignored`. Both VLESS and Trojan passed validation, local negotiation, socket attribution and teardown on macOS 27.0.1 arm64 with Xray 26.11.9.

The project declares the Rust toolchain in mise.toml. See the [product baseline](docs/baseline.md), [decision records](docs/adr), [foreground connection proposal](openspec/changes/archive/2026-11-28-foreground-connection/proposal.md) and [research plan](docs/research.md).
