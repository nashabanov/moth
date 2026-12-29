# <img src="docs/images/moth.png" alt="" width="48"> Moth

An Xray client for macOS with a terminal dashboard, menu bar and system tunnel.

[![Latest release](https://img.shields.io/github/v/release/nashabanov/moth)](https://github.com/nashabanov/moth/releases/latest)
[![CI](https://github.com/nashabanov/moth/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nashabanov/moth/actions/workflows/ci.yml)
[![Codecov](https://codecov.io/github/nashabanov/moth/graph/badge.svg?branch=main)](https://codecov.io/github/nashabanov/moth)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

<img src="docs/images/dashboard.png" width="100%" alt="Terminal dashboard with office connected over SOCKS5, a successful HTTPS check and keyboard shortcuts">

<img src="docs/images/menu.png" width="249" alt="Native Moth menu with office checked, last successful latency, Disconnect and Open in Terminal">

## Key capabilities

- Connect one app through a local proxy or route system traffic and DNS through the tunnel.
- Save named profiles from share links or local Xray JSON.
- Switch between them from the CLI, dashboard or optional [menu bar](docs/menu-bar.md).
- Test HTTPS delivery through another profile while your proxy stays connected.
- Inspect session status and local attempt logs.

## Installation

On **Apple silicon**, Homebrew installs the CLI, tunnel helper and Xray 26.11.9.
The old `nashabanov/moth` tap has retired. [Move existing installations](docs/installation.md#move-from-the-old-tap) before upgrading.

```sh
brew tap nashabanov/tap
brew trust --formula nashabanov/tap/moth-xray
brew install nashabanov/tap/moth
```

**Using 0.1.0?** [Set the Xray path](docs/installation.md#homebrew) before connecting.

[Optional menu bar](docs/menu-bar.md#homebrew-installation) · [CLI archive](docs/installation.md#cli-archive) · [Build from source](docs/installation.md#source) · [Upgrade or remove](docs/installation.md)

## Quick start

Run `moth edit`. Replace this synthetic URL with a trusted share link before
saving. Moth stores credentials in private plaintext files.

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
the local listener is ready. Ping checks HTTPS through the profile. Open a page
in your app to check its settings. Clear the app proxy and run `moth down` to disconnect.

For system traffic and DNS, disconnect the proxy first, then follow the
[system tunnel guide](docs/system-tunnel.md) starting with `moth tunnel setup`.
Setup requires administrator approval. The tunnel needs IPv4 and IPv6.

## Compatibility

Use **VLESS or Trojan** over [six transports](docs/profiles.md#share-link-compatibility), including TCP, WebSocket and gRPC.
Tunnel trials covered macOS 26.7.2 and 26.7.3. Testing on 27.0.1 covers local workflows only.
Intel, sleep, Wi-Fi roaming and active reboot remain [unverified](docs/troubleshooting.md#known-limitations).

## Documentation

[First connection](docs/getting-started.md) · [Commands](docs/commands.md) ·
[Troubleshooting](docs/troubleshooting.md) · [All guides](docs/README.md) ·
[Changelog](CHANGELOG.md)

## License

[MIT](LICENSE) © 2026 Nikita Shabanov
