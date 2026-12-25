# Moth 0.1.0

Moth brings named Xray profiles to the macOS terminal and menu bar. Start a local proxy, check a profile with an HTTPS request, or set up a system tunnel from the CLI.

[Get started](../README.md#quick-start) · [Install or remove](installation.md) · [Upgrade from development builds](../CHANGELOG.md) · [Known limitations](troubleshooting.md#known-limitations)

Apple silicon packages use Xray 26.11.9. Homebrew is the primary channel for the menu bar. The CLI archive contains both the terminal client and its matching tunnel helper. Install Xray separately for archive and source builds.

Verify `moth-0.1.0-macos-arm64.tar.gz` against its companion `.sha256` before extraction. The [installation guide](installation.md#cli-archive) includes the verification command.

## Upgrading

Stop the running daemon with the previous CLI before replacing it. Upgrade the CLI and helper together. If you use the system tunnel, repeat `moth tunnel setup`. Review migrated profiles with `moth edit`.

## Tested platforms and limits

Dual-stack tunnel tests covered macOS 26.7.2 and 26.7.3 on Apple silicon. Tests on macOS 27.0.1 covered local workflows only. Intel Macs, physical Wi-Fi roaming, sleep, reboot and competing VPNs remain unverified.

Moth does not reconnect automatically. Stop sensitive traffic before changing routes. Tunnel monitoring cannot guarantee continuous isolation during a route change.
