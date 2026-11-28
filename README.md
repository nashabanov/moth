# Moth

Moth runs one foreground Xray session on macOS. Install Xray 26.11.9 on PATH and start Moth with an existing, trusted Xray JSON file.

```sh
cargo run --locked -- up --config /path/to/config.json
```

Moth prints Connecting, Connected and shutdown transitions. Connected records the time of a successful local SOCKS5 no-auth handshake. Moth checks that the child owns both the listener and the server side of that probe connection. Remote reachability remains untested. Press Ctrl-C or send SIGTERM to stop. If cleanup fails, the foreground host reports outstanding resources and accepts another signal to retry. An abrupt supervisor kill can leave resources behind.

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
