# Menu bar

The accessory reads the named catalog and the existing user daemon once per second and when the menu opens. Opening it does not start the daemon. Select a saved profile to activate it and use Disconnect to stop the session. Quit leaves accepted work running. Manage [system tunnels](system-tunnel.md) through the CLI.

Latency shows the most recent successful ping for the exact saved revision among the daemon's last 32 completed attempts. The checkmark identifies the running revision. Hover over a measured row or the connection summary for the original check time. If the running revision leaves the list, its captured name appears below the summary. Restarting the daemon clears this in-memory history. A missing measurement stays blank. Refresh never runs ping.

## Homebrew installation

Homebrew is the primary installation method on Apple silicon. The menu formula depends on the qualified Xray and keeps its private client inside Moth.app. The independent `moth` formula provides the public CLI and tunnel helper.

```sh
brew tap nashabanov/moth https://github.com/nashabanov/moth.git
brew trust --formula nashabanov/moth/moth-menu nashabanov/moth/moth-xray
brew install nashabanov/moth/moth-menu
open "$(brew --prefix)/opt/moth-menu/libexec/Moth.app"
```

Quit the companion before upgrading or removing it. Check the current session and stop the daemon with its matching CLI before replacing or removing its executable. See [removal](installation.md#removal). The bundled executable is at `$(brew --prefix)/opt/moth-menu/libexec/Moth.app/Contents/MacOS/moth`.

- Upgrade with `brew upgrade nashabanov/moth/moth-menu` and reopen the same opt path.
- For rollback, save a copy of the previous Moth.app before upgrading. Quit the new version and open the saved compatible copy. Keep the matching Xray available. Homebrew can prune older kegs during upgrades.
- Remove the companion with `brew uninstall nashabanov/moth/moth-menu`. This leaves the separate CLI installation and the user catalog in place.

## Local build and installation

Use a Mac with Swift and the macOS SDK, Rust, Cargo, Python 3 and the qualified Xray from the [CLI installation guide](installation.md). Run from the checkout root.

```sh
scripts/build-macos-menu.sh
open target/Moth.app
```

The script prints the bundle path and writes an ad hoc signed local ZIP alongside it. Use the printed location if Cargo uses a custom target directory. Copy Moth.app to Applications for manual launch. The companion checks inherited PATH first, then its formula dependency when packaged, then the legacy Homebrew locations under /opt/homebrew and /usr/local. A daemon already running keeps its original environment. No login item is installed.

**Open in Terminal** starts the bundled TUI in a new Terminal.app session. Allow Terminal automation when macOS asks. If denied, check System Settings → Privacy & Security → Automation or run `moth` in a terminal. After a launch timeout, check for an existing window before retrying.

To roll back, quit the accessory and remove its bundle or restore a previous compatible build. This leaves the CLI and saved catalog in place. Stop the daemon explicitly before replacing a version that started it if you need to change the daemon version.

## Compatibility

The private menu status request uses version 8. Public status stays on version 1. If a running daemon is too old, check `moth status` and plan a session interruption before using `moth daemon down` followed by `moth daemon up` with the matching executable.
