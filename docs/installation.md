# Installation and removal

For Apple silicon Macs, use Xray 26.11.9. Before the v0.1.0 tag, use the [source build](#source). After installation, [connect your first app](getting-started.md).

## Homebrew

The formula builds the CLI and helper together and installs a separate, keg-only Xray 26.11.9 dependency. For the 0.1.0 release, once its tag is available, run:

```sh
brew tap nashabanov/moth https://github.com/nashabanov/moth.git
brew trust --formula nashabanov/moth/moth nashabanov/moth/moth-xray
brew install nashabanov/moth/moth
export PATH="$(brew --prefix nashabanov/moth/moth-xray)/bin:$PATH"
xray version
```

## CLI archive

For Apple silicon, download `moth-0.1.0-macos-arm64.tar.gz` and its `.sha256` file from the same GitHub Release. Move both files into a fresh directory and run the following commands there. Stop if verification fails. Keep the two executables together. Install Xray 26.11.9 separately and confirm `xray version` before connecting.

```sh
archive=moth-0.1.0-macos-arm64.tar.gz
digest=$(shasum -a 256 < "$archive") &&
  printf '%s  %s\n' "${digest%% *}" "$archive" | cmp - "$archive.sha256" &&
  tar -xzf "$archive" &&
  export PATH="$PWD/moth-0.1.0-macos-arm64:$PATH"
```

## Source

Use the current checkout for local testing. For a release build, first check out the matching tag. Install Rust, Cargo, Python 3 and the macOS command line tools. From the repository root, build both executables with the workspace lockfile. Choose a new installation directory per version. Keep Xray 26.11.9 on PATH.

```sh
mkdir -p "$HOME/.local/opt"
scripts/install-macos-source.sh "$HOME/.local/opt/moth-0.1.0"
export PATH="$HOME/.local/opt/moth-0.1.0/bin:$PATH"
```

## Upgrade or reinstall

1. Check `moth status`. Quit the menu and close the TUI. Both leave accepted work running. Use the current matching CLI to run `moth daemon down` and wait for confirmation. For an older daemon without that command, disconnect using its matching client and stop it using its original management procedure.
2. Keep a private copy of the catalog and the old matched package for rollback. Use `brew upgrade nashabanov/moth/moth` or `brew reinstall nashabanov/moth/moth`. For an archive or source build, choose a new directory and update PATH.
3. Confirm `command -v moth`, `moth --version` and `xray version` in a fresh shell. If you use a tunnel, repeat `moth tunnel setup` as the connecting user. For an uncertain outcome, follow [recovery guidance](troubleshooting.md) before retrying.
4. Verify the saved profile and reconnect explicitly. To roll back, stop the new daemon first, restore the matching pair and repeat setup if enrolled.

## Removal

Quit the menu and stop the shared daemon before removing its executable. For a menu-only installation use the bundled CLI.

```sh
"$(brew --prefix)/opt/moth-menu/libexec/Moth.app/Contents/MacOS/moth" daemon down
```

With the standalone CLI, run `moth daemon down`. If you enrolled the privileged helper, then run `moth tunnel uninstall` with the matching CLI and approve removal. Stop if either operation fails. Confirm ordinary connectivity before continuing.

| Installation | Remove |
| --- | --- |
| Homebrew menu | `brew uninstall nashabanov/moth/moth-menu` |
| Homebrew CLI | `brew uninstall nashabanov/moth/moth` |
| CLI archive | Remove the extracted version directory and its PATH entry. |
| Source | Run `cargo uninstall --root "$HOME/.local/opt/moth-0.1.0" moth moth-tunnel-helper` for the example root. Remove the PATH entry. Cargo can leave metadata and an empty bin directory. Remove the dedicated root only after checking its contents. |

Homebrew may remove the engine with the last client. If `brew list --formula` still lists `moth-xray` and no other application needs it, run `brew uninstall nashabanov/moth/moth-xray`. Remove its PATH entry and any app-specific proxy settings. If no other formula uses the tap, run `brew untap nashabanov/moth`.

Package removal preserves credentials and history. For a full data reset, first back up what you need, review `~/Library/Application Support/Moth` (or your custom catalog directory) and remove only confirmed Moth data. External JSON files remain yours. Leave ambiguous runtime files untouched.
