# Moth 0.1.2

The CLI, menu bar and pinned Xray package now come from the
[shared Homebrew tap](https://github.com/nashabanov/homebrew-tap).
This release removes the recipes from the Moth repository.
Existing `nashabanov/moth` users should [move their installed packages](installation.md#move-from-the-old-tap)
before upgrading. The profile format is unchanged.

### Installation and upgrade

On an Apple silicon Mac, install the CLI and its matching tunnel helper with

```sh
brew tap nashabanov/tap
brew trust --formula nashabanov/tap/moth-xray
brew install nashabanov/tap/moth
```

For the [optional menu](menu-bar.md#homebrew-installation), install
`nashabanov/tap/moth-menu`. If you already use the shared tap, quit the menu
and stop the daemon with the old client before running `brew upgrade`.
Repeat `moth tunnel setup` if enrolled.

### Downloads and compatibility

[Verify the CLI archive](installation.md#cli-archive) against the matching
`moth-0.1.2-macos-arm64.tar.gz.sha256` file before extraction. Archive and
[source](installation.md#source) users supply Xray 26.11.9 separately.
The [platform limits](troubleshooting.md#known-limitations) are unchanged.
System tunnels require IPv4 and IPv6. Sleep, Wi-Fi roaming and reboot during
an active session remain unverified.

---

# Moth 0.1.1

The dashboard now distinguishes the selected profile from the active connection
and shows the age and duration of saved checks when available. The menu shows
the last successful duration beside the profile. Hover for the original check time.

Homebrew builds can find Xray without a manual PATH export. An existing Xray
on PATH still takes priority. Startup errors now explain how to check the engine.

### Installation and upgrade

Prebuilt Homebrew bottles are available for both clients on Apple silicon with
macOS Tahoe and the standard Homebrew prefix.

Follow the [Homebrew instructions](installation.md#homebrew) for the CLI and
[optional menu](menu-bar.md#homebrew-installation). Quit the menu and stop the
daemon with the old client before upgrading. Keep the CLI and helper together.
Repeat `moth tunnel setup` if enrolled.

### Downloads

The CLI archive is `moth-0.1.1-macos-arm64.tar.gz`. Download its matching
`.sha256` file and [verify it before extraction](installation.md#cli-archive).
[Source builds](installation.md#source) remain available.

### Requirements and limitations

Use an Apple silicon Mac and Xray 26.11.9. Archive and source users supply Xray
separately. The system tunnel requires IPv4 and IPv6. Check the
[platform limits](troubleshooting.md#known-limitations) before using it.
Moth does not reconnect automatically. Sleep, Wi-Fi roaming and reboot during an
active session remain unverified. If helper removal reports an uncertain outcome,
inspect the installation before retrying.

---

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
