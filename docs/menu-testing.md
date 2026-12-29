# Menu bar verification

## Internal ZIP verification

**First launch remains unverified for distribution.** Gatekeeper rejected the Safari download of the ad hoc 0.1.0 test build on macOS 27.0.1. The [local build](menu-bar.md#local-build-and-installation) passed on that Mac. If per-app approval is unavailable, stop and use the local build.

The candidate workflow keeps the ad hoc signed menu ZIP and its SHA-256 file in the CI artifact. Only the CLI archive and checksum go into the release draft. For an internal browser trial, download both menu files from the same test build. Install Xray separately. If Safari expands the ZIP automatically, leave the app closed and recover the original ZIP from Trash. Check the original archive before using the app. In the download directory substitute the test version and use a fresh extraction directory.

```sh
zip=Moth-0.1.2-macos-arm64.zip
digest=$(shasum -a 256 < "$zip") &&
  printf '%s  %s\n' "${digest%% *}" "$zip" | cmp - "$zip.sha256" &&
  mkdir Moth-install &&
  ditto -x -k "$zip" Moth-install &&
  codesign --verify --deep --strict Moth-install/Moth.app
```

Only open the app after all checks succeed. The checksum detects changed bytes and provides no proof of publisher identity. Move Moth.app from Moth-install to Applications and launch it in Finder. If macOS cannot verify the developer, confirm the source and integrity first. For a trusted app, dismiss the warning without moving the app to Trash, then use System Settings → Privacy & Security → Open Anyway if available and confirm the exception for Moth. Stop if macOS reports damage or malware. Follow [Apple's guidance](https://support.apple.com/en-us/102445). Keep Gatekeeper enabled and retain quarantine metadata.

## Standard release build

From the checkout root on Apple silicon, use the version in Cargo.toml. The candidate workflow checks the menu ZIP against the workspace version and tests checksum rejection before uploading the CI artifact.

```sh
scripts/build-macos-menu.sh --dist dist
tests/packaging/menu-release.sh dist 0.1.2
```

The check compares the checksum with the exact archive before extraction, verifies both ad hoc signatures, architecture and version, and confirms that a modified copy fails verification. Run `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh dist/Moth-0.1.2-macos-arm64.zip` to exercise this archive through Launch Services with two loopback peers. Supply the actual release filename.

## Local verification

Run `scripts/test-macos-menu.sh` to extract the local ZIP, verify its signature, launch the accessory through Launch Services and exercise the bundled CLI against loopback peers. The launch uses a temporary catalog, a separate runtime directory and a system-only PATH. Use `MOTH_TEST_HOMEBREW=1 scripts/test-macos-menu.sh` to also activate a synthetic profile from the native menu with the system-only PATH. This extra check requires Xray in one of the Homebrew locations above.

For an archive-only check, run `tests/packaging/macos-menu.sh "target/Moth-$(uname -m)-local.zip" --local`. The default `--standard` checks the versioned distribution ZIP and checksum. Reserve `--release` for the optional notarized variant.

Run `tests/packaging/menu-formula.sh` after populating the Cargo cache. Check out the [shared tap](https://github.com/nashabanov/homebrew-tap) at `../homebrew-tap` or set `MOTH_TAP` to its absolute path. The test uses a disposable Homebrew prefix with staged local sources and a synthetic formula revision. It exercises the formula installation methods and Homebrew keg operations without fetching a tagged release or changing the installed tap. It needs a macOS GUI session and Homebrew.

To include a real Terminal.app window, run `MOTH_TEST_TERMINAL=1 scripts/test-macos-menu.sh`. The latter may prompt for Automation permission. It exits the test dashboard and can leave an idle shell open.

For an isolated Homebrew cycle with the real engine, set `MOTH_TEST_XRAY_ZIP` to the absolute path of the upstream arm64 archive and run `tests/packaging/menu-formula.sh`. The fixture verifies the formula digest, installs into a disposable prefix and exercises proxy recovery before and after removing the separate CLI and reinstalling the engine. This uses local checkouts and a synthetic menu revision. Public tap resolution and privilege changes require separate trials.
