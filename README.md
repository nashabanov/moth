# Moth

[![CI](https://github.com/nashabanov/moth/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nashabanov/moth/actions/workflows/ci.yml)
[![Codecov](https://codecov.io/github/nashabanov/moth/graph/badge.svg?branch=main)](https://codecov.io/github/nashabanov/moth)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**An Xray client for macOS.** Connect individual apps through a local proxy
or route system traffic and DNS through a [system tunnel](docs/system-tunnel.md).

## Key capabilities

- Save VLESS and Trojan profiles from share links or local Xray JSON.
- Switch profiles from the CLI, terminal dashboard or optional [menu bar](docs/menu-bar.md).
- Check HTTPS delivery through a saved profile while another proxy stays connected.
- Inspect session status and local attempt logs after a failure.

## Xray compatibility

Moth supports **VLESS** and **Trojan** outbounds with Xray 26.11.9.
The same transport and security combinations apply to both share-link formats.

| Transport | Link `type` | TLS | REALITY | `security=none` |
| --- | --- | :---: | :---: | :---: |
| Raw TCP (default) | `raw`, `tcp` | ✅ | ✅ | ✅ |
| WebSocket | `ws`, `websocket` | ✅ | ❌ | ✅ |
| HTTPUpgrade | `httpupgrade` | ✅ | ❌ | ✅ |
| gRPC | `grpc`, `gun` | ✅ | ✅ | ✅ |
| XHTTP | `xhttp`, `splithttp` | ✅ | ✅ | ✅ |
| mKCP | `kcp`, `mkcp` | ✅ | ❌ | ✅ |

- **VLESS** requires an explicit `security` value. Both `xtls-rprx-vision` and
  `xtls-rprx-vision-udp443` require raw TCP with TLS or REALITY.
- **Trojan** defaults to TLS. Using `security=none` exposes the password in transit.
- **Local Xray JSON** supports one unauthenticated SOCKS5 or HTTP loopback
  listener (TCP only) and one outbound. Custom routing is unsupported.

See [profile options](docs/profiles.md#share-link-compatibility) and
[tested examples](docs/share-link-matrix.md).

## Installation

Requires Apple silicon and Xray 26.11.9. The Homebrew formulas target **v0.1.0**.
Until the tag is available, use the [source build](docs/installation.md#source).

```sh
brew tap nashabanov/moth https://github.com/nashabanov/moth.git
brew trust --formula nashabanov/moth/moth nashabanov/moth/moth-xray
brew install nashabanov/moth/moth
export PATH="$(brew --prefix nashabanov/moth/moth-xray)/bin:$PATH"
xray version
```

The optional [menu bar companion](docs/menu-bar.md) has its own Homebrew formula.

## Quick start

Run `moth edit` and add a profile. Replace the example URL with your own trusted
share link before saving. Moth stores credentials in private plaintext files.

```toml
[profiles.office]
url = "trojan://synthetic@proxy.example.invalid:443"
```

```sh
moth up office
moth status
moth ping office
```

Set your app's proxy to the endpoint printed by `moth up`. **Connected** means
the local listener is ready. `moth ping` tests one HTTPS request through the profile.

Clear the app's proxy setting and run `moth down` to disconnect.
Closing the dashboard or menu leaves the session running.

## Documentation

- [First connection](docs/getting-started.md) · [Profiles and supported transports](docs/profiles.md)
- [Command reference](docs/commands.md) · [Terminal dashboard](docs/terminal-dashboard.md)
- [Status, ping and logs](docs/diagnostics.md) · [Troubleshooting](docs/troubleshooting.md)
- [All guides](docs/README.md) · [Development](docs/development.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE) © 2026 Nikita Shabanov
