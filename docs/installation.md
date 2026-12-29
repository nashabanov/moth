# Installation and removal

For Apple silicon Macs, use Xray 26.11.9. After installation, [connect your first app](getting-started.md).

## Homebrew

Install the CLI and its matching tunnel helper. Homebrew also installs
`moth-xray` as a separate keg-only dependency. This leaves your normal
`xray` command unchanged. If you have the old custom tap, [migrate first](#move-from-the-old-tap).
The fully qualified install trusts the requested formula. Homebrew requires
[separate trust](https://docs.brew.sh/Tap-Trust) for the third-party dependency.

```sh
brew tap nashabanov/tap
brew trust --formula nashabanov/tap/moth-xray
brew install nashabanov/tap/moth
moth --version
```

Since **0.1.1**, start Moth directly. The first executable Xray on
the daemon's PATH wins. If none is present, Moth uses the installed
`moth-xray` dependency. An incompatible first executable stops startup.
Check the dependency with `"$(brew --prefix nashabanov/tap/moth-xray)/bin/xray" version`.

**Using 0.1.0?** Start the CLI from a shell where the qualified engine is on PATH.
For that version run `export PATH="$(brew --prefix)/opt/moth-xray/bin:$PATH"`
before starting the daemon.

Homebrew selects prebuilt Apple silicon bottles for the CLI and menu bar on macOS Tahoe
with the standard `/opt/homebrew` prefix. Other configurations may build from source.
Source builds require
Rust and the macOS command line tools. To explicitly select source on a new install,
use `brew install --build-from-source nashabanov/tap/moth` in place of the install
command above. The [menu bar](menu-bar.md#homebrew-installation) is optional.

## Move from the old tap

Moth 0.1.2 retires the custom `nashabanov/moth` tap. If you already use
`nashabanov/tap`, follow [Upgrade or reinstall](#upgrade-or-reinstall).

Check `brew list --formula --versions` and record which clients you use. Keep a
private backup of `~/Library/Application Support/Moth` or your custom catalog
and any referenced files. Profiles contain credentials. Quit the menu and TUI.
Follow the [shutdown steps](#removal) with the old CLI, including
`moth tunnel uninstall` if enrolled. Stop if cleanup fails.

Homebrew can move installed packages when it sees the old recipes disappear.
Connect the destination before updating. Skip the trust and reinstall lines
for any client you do not use.

```sh
HOMEBREW_NO_AUTO_UPDATE=1 brew tap nashabanov/tap
brew trust --formula nashabanov/tap/moth-xray
brew trust --formula nashabanov/tap/moth
brew trust --formula nashabanov/tap/moth-menu
brew update
brew untap nashabanov/moth
brew reinstall nashabanov/tap/moth
brew reinstall nashabanov/tap/moth-menu
```

Reinstalling refreshes each client's recorded Xray dependency. If Homebrew
already skipped the move or refuses to untap because it still owns packages,
remove only the installed Moth packages, clients first. The short names also
work after the old recipes disappear. Never force removal or ignore dependents.

```sh
HOMEBREW_NO_AUTOREMOVE=1 brew uninstall --formula moth-menu
HOMEBREW_NO_AUTOREMOVE=1 brew uninstall --formula moth
brew uninstall --formula moth-xray
brew untap nashabanov/moth
```

After manual removal, reinstall the same [CLI](#homebrew) or
[menu](menu-bar.md#homebrew-installation) packages from the shared tap.
Remove any obsolete 0.1.0 PATH export. Confirm your saved profiles, repeat
`moth tunnel setup` if previously enrolled and reconnect explicitly.
For rollback, use the matching [CLI archive](#cli-archive) from an earlier
release or a [saved menu app](menu-bar.md#homebrew-installation).

## CLI archive

Download the arm64 CLI tarball and its `.sha256` file from the same [GitHub Release](https://github.com/nashabanov/moth/releases/latest). Use the version you downloaded in the example below. Move both files into a fresh directory and run the following commands there. Stop if verification fails. Keep the two executables together. Install Xray 26.11.9 separately and confirm `xray version` before connecting.

```sh
version=0.1.2
archive="moth-$version-macos-arm64.tar.gz"
digest=$(shasum -a 256 < "$archive") &&
  printf '%s  %s\n' "${digest%% *}" "$archive" | cmp - "$archive.sha256" &&
  tar -xzf "$archive" &&
  export PATH="$PWD/moth-$version-macos-arm64:$PATH"
```

## Source

Use the current checkout for local testing. For a release build, first check out the matching tag. Install Rust, Cargo, Python 3 and the macOS command line tools. From the repository root, build both executables with the workspace lockfile. Choose a new installation directory per version. Keep Xray 26.11.9 on PATH.

```sh
mkdir -p "$HOME/.local/opt"
scripts/install-macos-source.sh "$HOME/.local/opt/moth-0.1.2"
export PATH="$HOME/.local/opt/moth-0.1.2/bin:$PATH"
```

## Upgrade or reinstall

1. Check `moth status`. Quit the menu and close the TUI. Both leave accepted work running. Use the current matching CLI to run `moth daemon down` and wait for confirmation. For an older daemon without that command, disconnect using its matching client and stop it using its original management procedure.
2. Keep a private copy of the catalog and the old matched package for rollback. Use `brew upgrade` to update all packages, `brew upgrade moth` for the CLI alone or `brew reinstall nashabanov/tap/moth` to reinstall it. For an archive or source build, choose a new directory and update PATH.
3. Confirm `command -v moth` and `moth --version` in a fresh shell. For archive and source builds, also check `xray version`. A temporary PATH export only applies to the current shell. Use the full path to the CLI in other shells. If you use a tunnel, repeat `moth tunnel setup` as the connecting user. For an uncertain outcome, follow [recovery guidance](troubleshooting.md) before retrying.
4. Verify the saved profile and reconnect explicitly. To roll back, stop the new daemon first, restore the matching pair and repeat setup if enrolled.

## Removal

Quit the menu and stop the shared daemon before removing its executable. For a menu-only installation use the bundled CLI.

```sh
"$(brew --prefix)/opt/moth-menu/libexec/Moth.app/Contents/MacOS/moth" daemon down
```

With the standalone CLI, run `moth daemon down`. If you enrolled the privileged helper, then run `moth tunnel uninstall` with the matching CLI and approve removal. Stop if either operation fails. Confirm ordinary connectivity before continuing.

| Installation | Remove |
| --- | --- |
| Homebrew menu | `brew uninstall moth-menu` |
| Homebrew CLI | `brew uninstall moth` |
| CLI archive | Remove the extracted version directory and its PATH entry. |
| Source | Run `cargo uninstall --root "$HOME/.local/opt/moth-0.1.2" moth moth-tunnel-helper` for the example root. Remove the PATH entry. Cargo can leave metadata and an empty bin directory. Remove the dedicated root only after checking its contents. |

Homebrew may remove the engine with the last client. If `brew list --formula` still lists `moth-xray` and no other application needs it, run `brew uninstall nashabanov/tap/moth-xray`. Remove any old PATH entry and any app-specific proxy settings. If no other formula uses the tap, run `brew untap nashabanov/tap`.

Package removal preserves credentials and history. For a full data reset, first back up what you need, review `~/Library/Application Support/Moth` (or your custom catalog directory) and remove only confirmed Moth data. External JSON files remain yours. Leave ambiguous runtime files untouched.
