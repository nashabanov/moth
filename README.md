# Moth

[![CI](https://github.com/nashabanov/moth/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nashabanov/moth/actions/workflows/ci.yml)
[![Codecov](https://codecov.io/github/nashabanov/moth/graph/badge.svg?branch=main)](https://codecov.io/github/nashabanov/moth)

**An Xray client for macOS.** Save VLESS and Trojan profiles, switch between them
from the terminal or menu bar, and check whether a request reaches its destination.

Use a local SOCKS5 or HTTP proxy for individual apps. For system traffic and DNS,
set up a [system tunnel](docs/usage.md#system-tunnel) from the CLI.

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

Run `moth` for the interactive profile list. Press Enter to connect, `p` to check,
`l` for logs and `q` to leave the session running. To disconnect, clear the app's
proxy setting and run `moth down`.

<!-- TUI screenshot: real profile list with distinct selection and active markers. -->
<!-- Menu bar screenshot: same synthetic profiles and observed check age. -->

## Documentation

- [Install, upgrade and remove](docs/installation.md)
- [Profiles and supported transports](docs/profiles.md)
- [Commands, status and system tunnel](docs/usage.md)
- [Troubleshooting and limitations](docs/troubleshooting.md)
- [Development](docs/development.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE) © 2026 Nikita Shabanov
