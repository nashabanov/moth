# macOS menu bar companion

The accessory reads the named catalog and the existing user daemon once per second and when the menu opens. Opening it does not start the daemon. Select a saved profile to activate it and use Disconnect to stop the session. Quit leaves accepted work running. Manage system tunnels through the CLI.

Latency shows the most recent successful ping for the exact saved revision among the daemon's last 32 completed attempts. The date and time belong to the original check. Restarting the daemon clears this in-memory history. A missing measurement stays blank. Refresh never runs ping.

The private menu status request uses version 8. Public status stays on version 1. If a running daemon is too old, check `moth status` and plan a session interruption before using `moth daemon down` followed by `moth daemon up` with the matching executable.

## Local build and installation

Use a Mac with Swift and the macOS SDK, Rust, Cargo, Python 3 and the qualified Xray from the [CLI installation guide](../README.md). Run from the checkout root.

```sh
scripts/build-macos-menu.sh
open target/Moth.app
```

The script prints the bundle path and writes an ad hoc signed local ZIP alongside it. Use the printed location if Cargo uses a custom target directory. Copy Moth.app to Applications for manual launch. The companion adds Homebrew's moth-xray and bin directories under /opt/homebrew and /usr/local to its inherited PATH. No login item is installed.

**Open in Terminal** starts the bundled TUI in a new Terminal.app session. Allow Terminal automation when macOS asks. If denied, check System Settings → Privacy & Security → Automation or run `moth` in a terminal. After a launch timeout, check for an existing window before retrying.

To roll back, quit the accessory and remove its bundle or restore a previous compatible build. This leaves the CLI and saved catalog in place. Stop the daemon explicitly before replacing a version that started it if you need to change the daemon version.

Run Diagnostics is pending the shared diagnostic coordinator. This build has no request for exporting the active configuration.

## Homebrew installation

Homebrew is the primary installation method on Apple silicon. Use the source formula once the tap and its matching release tag are available. For an unreleased checkout use the local build above. The menu formula depends on the qualified Xray and keeps its private client inside Moth.app. The independent `moth` formula provides the public CLI and tunnel helper.

```sh
brew tap nashabanov/moth https://github.com/nashabanov/moth.git
brew trust --formula nashabanov/moth/moth-menu nashabanov/moth/moth-xray
brew install nashabanov/moth/moth-menu
open "$(brew --prefix)/opt/moth-menu/libexec/Moth.app"
```

Quit the companion before upgrading or removing it. If replacing the daemon too, check the current session and schedule a disconnect first. The bundled executable is at `$(brew --prefix)/opt/moth-menu/libexec/Moth.app/Contents/MacOS/moth`.

- Upgrade with `brew upgrade nashabanov/moth/moth-menu` and reopen the same opt path.
- For rollback, save a copy of the previous Moth.app before upgrading. Quit the new version and open the saved compatible copy. Keep the matching Xray available. Homebrew can prune older kegs during upgrades.
- Remove the companion with `brew uninstall nashabanov/moth/moth-menu`. This leaves the separate CLI installation and the user catalog in place.

## Internal ZIP verification

**First launch remains unverified for distribution.** Gatekeeper rejected the Safari download of the ad hoc 0.1.0 test build on macOS 27.0.1. The [local build](#local-build-and-installation) passed on that Mac. If per-app approval is unavailable, stop and use the local build.

The tag workflow keeps the ad hoc signed menu ZIP and its SHA-256 file in the CI artifact. Only the CLI archive and checksum go into the release draft. For an internal browser trial, download both menu files from the same test build. Install Xray separately. If Safari expands the ZIP automatically, leave the app closed and recover the original ZIP from Trash. Check the original archive before using the app. In the download directory substitute the test version and use a fresh extraction directory.

```sh
zip=Moth-0.1.0-macos-arm64.zip
digest=$(shasum -a 256 < "$zip") &&
  printf '%s  %s\n' "${digest%% *}" "$zip" | cmp - "$zip.sha256" &&
  mkdir Moth-install &&
  ditto -x -k "$zip" Moth-install &&
  codesign --verify --deep --strict Moth-install/Moth.app
```

Only open the app after all checks succeed. The checksum detects changed bytes and provides no proof of publisher identity. Move Moth.app from Moth-install to Applications and launch it in Finder. If macOS cannot verify the developer, confirm the source and integrity first. For a trusted app, dismiss the warning without moving the app to Trash, then use System Settings → Privacy & Security → Open Anyway if available and confirm the exception for Moth. Stop if macOS reports damage or malware. Follow [Apple's guidance](https://support.apple.com/en-us/102445). Keep Gatekeeper enabled and retain quarantine metadata.

## Standard release build

From the checkout root on Apple silicon, use the version in Cargo.toml. The tag workflow checks the menu ZIP against the pushed tag and tests checksum rejection before uploading the CI artifact.

```sh
scripts/build-macos-menu.sh --dist dist
tests/packaging/menu-release.sh dist 0.1.0
```

The check compares the checksum with the exact archive before extraction, verifies both ad hoc signatures, architecture and version, and confirms that a modified copy fails verification. Run `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh dist/Moth-0.1.0-macos-arm64.zip` to exercise this archive through Launch Services with two loopback peers. Supply the actual release filename.

## Optional Developer ID release

The Homebrew build and internal ZIP tests require no Apple signing credentials. The following steps apply only to an approved notarized variant and remain unverified. Use a clean build directory on a release Mac with a Developer ID Application identity and an authorized notary keychain profile. Keep signing credentials outside the checkout.

```sh
set -eu
app=$(scripts/build-macos-menu.sh)
out=$(dirname "$app")
codesign --force --options runtime --timestamp --sign "$IDENTITY" "$app/Contents/MacOS/moth"
codesign --force --options runtime --timestamp --sign "$IDENTITY" \
  --entitlements macos/MenuBar/Release.entitlements "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --keepParent "$app" "$out/Moth-submit.zip"
xcrun notarytool submit "$out/Moth-submit.zip" --keychain-profile "$NOTARY_PROFILE" --wait
```

Confirm acceptance before stapling and creating the distribution archive.

```sh
xcrun stapler staple "$app"
zip="$out/Moth-$(uname -m)-notarized.zip"
ditto -c -k --keepParent "$app" "$zip"
(cd "$out" && shasum -a 256 "$(basename "$zip")" > "$(basename "$zip").sha256")
tests/packaging/macos-menu.sh "$zip" --release
```

Complete the [macOS acceptance checks](../openspec/changes/archive/2026-12-12-implement-macos-menu-bar/acceptance.md) before publishing.

## Local verification

Run `scripts/test-macos-menu.sh` to extract the local ZIP, verify its signature, launch the accessory through Launch Services and exercise the bundled CLI against loopback peers. The launch uses a temporary catalog, a separate runtime directory and a system-only PATH. Use `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh` to also activate a synthetic profile from the native menu with the system-only PATH. This extra check requires Xray in one of the Homebrew locations above.

For an archive-only check, run `tests/packaging/macos-menu.sh "target/Moth-$(uname -m)-local.zip" --local`. The default `--standard` checks the versioned distribution ZIP and checksum. Reserve `--release` for the optional notarized variant.

Run `tests/packaging/menu-formula.sh` after populating the Cargo cache. It uses a disposable Homebrew prefix with staged local sources and a synthetic formula revision. It exercises the formula installation methods and Homebrew keg operations without fetching a tagged release or changing the installed tap. It needs a macOS GUI session and Homebrew.

To include a real Terminal.app window, run `MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh`. The latter may prompt for Automation permission. It exits the test dashboard and can leave an idle shell open.
