# Moth

[![codecov](https://codecov.io/github/nashabanov/moth/graph/badge.svg?branch=main)](https://codecov.io/github/nashabanov/moth)

Moth runs a user-owned local proxy or a system tunnel on macOS with external Xray 26.11.9. Run `moth` to open the terminal interface. The examples assume the CLI and the qualified Xray are on PATH.

The optional [macOS menu bar companion](docs/menu-bar.md) switches profiles and shows recent ping results. [Homebrew](docs/menu-bar.md#homebrew-installation) is the primary installation method for the menu. Until the formula and matching tag are published, use the [local build](docs/menu-bar.md#local-build-and-installation).

### Installing the macOS CLI

**Homebrew.** The formula builds the CLI and helper together and installs a separate, keg-only Xray 26.11.9 dependency. For the 0.1.0 release, once its tag is available, run:

```sh
brew tap nashabanov/moth https://github.com/nashabanov/moth.git
brew trust --formula nashabanov/moth/moth nashabanov/moth/moth-xray
brew install nashabanov/moth/moth
export PATH="$(brew --prefix nashabanov/moth/moth-xray)/bin:$PATH"
xray version
```

**Release archive.** For Apple silicon, download `moth-0.1.0-macos-arm64.tar.gz` and its `.sha256` file from the same GitHub Release. In the download directory, run the following commands. Keep the two executables together. Install Xray 26.11.9 separately and confirm `xray version` before connecting.

```sh
shasum -a 256 -c moth-0.1.0-macos-arm64.tar.gz.sha256
tar -xzf moth-0.1.0-macos-arm64.tar.gz
export PATH="$PWD/moth-0.1.0-macos-arm64:$PATH"
```

**Cargo source install.** From a checkout of the release tag with Rust, Cargo and Python 3 installed, build both executables with the workspace lockfile. Choose a new installation directory per version. Keep Xray 26.11.9 on PATH.

```sh
git checkout v0.1.0
mkdir -p "$HOME/.local/opt"
scripts/install-macos-source.sh "$HOME/.local/opt/moth-0.1.0"
export PATH="$HOME/.local/opt/moth-0.1.0/bin:$PATH"
```

For all channels, `moth up NAME` starts the local proxy without helper setup. For the system tunnel, run `moth tunnel setup` as the connecting user and approve the administrator prompt. Before upgrading, run `moth daemon down` with the current installation and wait for confirmation. If the installed daemon predates this command, disconnect the session with its matching CLI and stop the verified daemon using its existing management procedure. Select the new package and repeat setup. Before removing the formula, archive directory or Cargo installation, run `moth tunnel uninstall` and wait for confirmation.

| Command | Purpose |
| --- | --- |
| `moth` | Open the profile list. |
| `moth edit` | Add, rename, change or delete profiles in an editor. |
| `moth up [NAME]` | Connect, switch, or choose a saved profile inline. |
| `moth down` | Disconnect the proxy and leave the daemon running. |
| `moth daemon up` | Start the user daemon without connecting or changing the active session. |
| `moth daemon down` | Disconnect, wait for cleanup and stop the user daemon. |
| `moth ping [NAME]` | Verify a saved profile, choosing interactively when the name is omitted. |
| `moth logs [NAME]` | Read the latest attempt or retained attempts under a historical name. |
| `moth status [--json]` | Inspect the current daemon session. |

### macOS tunnel lifecycle

Build the CLI and its companion together with `scripts/build-macos-tunnel.sh`. This builds the release helper first and embeds its SHA-256 in the CLI. Keep both executables in the same directory. Use `scripts/build-macos-tunnel.sh debug` for the debug profile.

Run `moth tunnel setup` as the user who will connect. Setup requests administrator approval, verifies the staged helper against the build digest and registers `org.moth.tunnel` with system launchd. Repeating setup reconciles the installation or upgrades it to the matching package. Run `moth tunnel uninstall` before removing the package.

`moth tunnel up NAME` starts the pinned Xray 26.11.9 profile, verifies its outbound connection to the profile resolver and requests both IPv4 and IPv6 routes. Moth checks the system resolver, route ownership and HTTPS delivery to `connectivitycheck.gstatic.com/generate_204` over both address families before reporting readiness. These checks repeat during a session. `moth tunnel down` cancels startup or disconnects and waits for cleanup. `moth status --json` exposes the active tunnel owner with `"tunnel": true`. The dual-stack rig qualified macOS 26.7.2 (25G332), arm64, with Xray 26.11.9. Other OS builds, Intel Macs and physical Wi-Fi roaming remain unverified.

### Named profiles

Run `moth edit` in a terminal. Moth opens a private TOML draft using `VISUAL`, then `EDITOR`, with `vi` as the fallback. Use one source field (`url` or `file`) per named table. The optional `tunnel_dns` field selects an IPv4 or IPv6 resolver for the macOS tunnel and defaults to Cloudflare’s `1.1.1.1`. File references are relative to the Moth profile directory or absolute, and require owner-only regular JSON files.

```toml
[profiles.office]
url = "trojan://synthetic@proxy.example.invalid:443"

[profiles.home]
file = "home.json"
```

Save and close the editor to validate the entire document. Invalid changes can be corrected in the same editor transaction. Reopening after another writer saved starts from the latest publication. `moth up office` connects or switches through the daemon and prints the verified endpoint. In a terminal, run `moth up` to choose beneath the command. Use ↑/↓ to move or `/` to filter by name. Enter applies the filter, then Enter on the highlighted row confirms it. The `>` marks your selection and `[active]` marks the connected revision. Esc or Ctrl-C cancels. Use `moth up PROFILE` in scripts or with redirected streams. Editing a table or deleting it leaves the running session intact. To reconnect after changing a profile, run `moth up NAME` explicitly.

On first edit with a legacy catalog, review the generated static JSON references before saving. Source URLs stay in the old catalog. A previously configured default link can be copied into a named table manually. The default data directory is `~/Library/Application Support/Moth`. It holds plaintext credentials in owner-only files. Keep the original catalog and settings for rollback. An ungraceful editor or client termination can leave a private draft or staged JSON directory there. Inspect it before removing anything. The accepted configuration may still reference imported JSON files. To return to the previous binary, disconnect explicitly, shut down the daemon, then use the preserved catalog. Subsequent named-profile edits live in the separate private snapshot.

### Connect from the terminal

Move with the arrows or j/k. Press / to search, Enter to finish typing, then Enter to connect. The highlight follows the cursor. The active badge stays with the running session. Press e to edit, p to verify, l to open logs, d to disconnect and q to close. In search and log views Ctrl-D disconnects. Escape backs out of those views or cancels a verification initiated by this interface. Closing the interface leaves the daemon serving the current session.

`moth up NAME` starts the daemon automatically. Interactive `moth up` does so once you confirm a profile. You can also run `moth daemon up` before saving your first profile. Repeating either daemon command succeeds if Moth can confirm the requested state.

`moth daemon down` also cancels pending work and disconnects an active system tunnel. The privileged helper stays installed. If cleanup fails, inspect `moth status`, resolve the reported problem and retry `moth daemon down`. Interrupting the command stops waiting while accepted cleanup continues. The next connection can start the daemon again.

The daemon checks local listener ownership and reports its actual endpoint. Selecting an unchanged active profile keeps its session. Confirming another profile preflights it before draining the old session. A startup failure after the old session has drained can leave the proxy disconnected. Read the attempt log for the failing stage.

### Verify and inspect

`moth ping office` sends one TLS-verified HTTPS HEAD through office to `https://connectivitycheck.gstatic.com/generate_204`. A 2xx response proves that request reached the destination. Redirects and certificate failures fail verification. Allow 10 seconds for the request, up to 30 seconds including isolated startup, and a separate cleanup deadline. An inactive profile receives a temporary loopback port. One verification runs at a time. The result records elapsed time and completion for the exact revision tested. Repeat the command for a fresh observation. For a batch, invoke ping once per name and collect each exit status.

Inspect `moth logs office` after a failed start or disconnect, even after the daemon exits. Private local history retains up to 32 attempts, 64 events per attempt and 1 MiB total. Stages include local validation, readiness, verification and release. Safe classifications from Xray appear alongside lifecycle events. Credentials and raw engine output stay out of the journal.

Scripts should pass names explicitly. Piping the interactive editor, selector or dashboard gives usage guidance and exits 2. Successful results use stdout, progress and errors use stderr. Operational failures exit 1. Interrupting a CLI connect or disconnect stops waiting and leaves accepted daemon work running. Inspect status before retrying. Interrupting ping requests cancellation and waits for cleanup. SIGINT and SIGTERM during those waits exit 130 and 143 respectively when cleanup succeeds. Losing the client leaves accepted work bounded by daemon deadlines.

`moth status --json` returns one versioned object. Read `phase`, `name`, `profile` (captured ID and revision), `generation`, `endpoint` and `ready_at_unix_ms` for the session. An optional `verification` contains its attempt, measured revision, completion time, elapsed milliseconds and outcome or failure. A successful status read exits zero even when the session phase is failed. An unreachable daemon reports a diagnostic on stderr.

### Recovering after an interrupted daemon

If the control socket is unreachable, Moth cannot report the proxy state. Inspect the private runtime directory, using the configured `MOTH_RUNTIME_DIR` when set.

```sh
runtime_dir=${MOTH_RUNTIME_DIR:-"$(getconf DARWIN_USER_TEMP_DIR)moth"}
ls -ld "$runtime_dir" "$runtime_dir/control.sock"
lsof -nP -a -U -- "$runtime_dir/control.sock"
```

Check the directory and socket types, owners and permissions. Compare any live socket holder with the Moth daemon you started or with the service owner's records. A filename, executable name, PID or free advisory lock alone cannot establish ownership. If evidence remains inconclusive, leave the entry in place and contact the operator responsible for the service. Once that operator resolves the verified conflict, explicitly retry the original `moth up` command.

If startup reports an occupied proxy port or cannot verify its listener, inspect TCP listeners on the configured port. Substitute your local inbound port for 1080.

```sh
lsof -nP -a -iTCP:1080 -sTCP:LISTEN
```

Compare the loopback address and port with your inbound configuration and confirm which service owns the listener. If ownership is unclear, leave it running and consult the responsible operator. After the owner resolves the conflict, run `moth up NAME` again. From a second shell, run `moth status --json` and confirm that `phase` is `connected` and `ready_at_unix_ms` has a value.

## Configuration

Use one explicit unauthenticated loopback TCP inbound (SOCKS5 or HTTP) and one outbound. For VLESS and Trojan, supported transports include raw TCP, WebSocket, HTTPUpgrade, gRPC, XHTTP and mKCP. The share-link compatibility table below lists the validated combinations. Import a regular JSON file up to 1 MiB. It supports flat server settings and the single-server Xray forms `vnext/users` and `servers`. The supported stream settings include inline TLS or REALITY client parameters. The schema rejects unknown fields, external file references, custom routing, UDP on the local listener and additional listeners.

This synthetic Trojan configuration exercises local readiness. Replace the outbound values with your server configuration for actual use.

```json
{
  "inbounds": [
    {"protocol": "socks", "listen": "127.0.0.1", "port": 1080, "settings": {"auth": "noauth"}}
  ],
  "outbounds": [
    {
      "protocol": "trojan",
      "settings": {"address": "example.invalid", "port": 443, "password": "synthetic"},
      "streamSettings": {"network": "raw", "security": "tls", "tlsSettings": {"serverName": "example.invalid"}}
    }
  ]
}
```

For VLESS, use protocol `vless` with server settings such as `{"address":"example.invalid","port":443,"id":"f39b56aa-a622-4a84-8ef0-05d857928227","encryption":"none"}`. Validation and launch use the same private copy of the original bytes and the input file's parent directory. Moth removes the copy during shutdown.

### Share-link compatibility

Moth accepts the following combinations on Xray 26.11.9. Trojan defaults to raw TCP and TLS. VLESS requires an explicit security value. To use plaintext, specify `security=none` explicitly. Plaintext exposes Trojan authentication material to observers on the path. [Field mappings, synthetic examples and verification evidence](docs/share-link-matrix.md)

| Transport | Security for VLESS and Trojan | Share-link options |
| --- | --- | --- |
| `raw`, `tcp` (default) | TLS, REALITY, none | Optional HTTP header with host and path lists. VLESS Vision and Vision `-udp443` require TLS or REALITY. |
| `ws`, `websocket` | TLS, none | Host, path, optional early-data length and the standard WebSocket subprotocol header. |
| `httpupgrade` | TLS, none | Host and path. |
| `grpc`, `gun` | TLS, REALITY, none | Optional service name (empty by default), optional authority, gun (default) or multi mode. |
| `xhttp`, `splithttp` | TLS, REALITY, none | Host, path, auto (default), packet-up, stream-up or stream-one. Inline options include headers, padding, upload limits, multiplexing and split download settings. |
| `kcp`, `mkcp` | TLS, none | UDP transport to the peer, optional MTU and interval. The local listener serves TCP. |

VLESS accepts UUIDs, custom IDs and client encryption strings. Trojan passwords are percent-decoded once. TLS options include SNI, fingerprints, ALPN, SHA-256 pins, certificate names and inline ECH. REALITY supports public keys, short IDs, spider paths and optional ML-DSA verification. The fixture exercises paired inline FinalMask settings. Unsupported settings and conflicting aliases reject the edit and preserve the last accepted revision.

Update the CLI and daemon together before using mKCP. Session identity in `moth status --json` reports `transport: "kcp"` for mKCP. Older clients with a closed transport enum cannot decode that value.

## Development and verification

Run `cargo fmt --check`, `cargo build --locked`, `cargo test --locked` and `python3 scripts/check-workspace.py`. The routine tests use synthetic configurations, loopback services and a pseudo-terminal. On macOS, run `cargo test --locked -- --ignored` with Xray, OpenSSL, Node.js, Python 3.11+, curl and local port 1080 available. The installed-engine tests exercise the share-link matrix and named terminal workflows, including HTTPS delivery through two independent peers, cancellation, retained logs and listener cleanup.

CI combines both test runs and requires at least 80% line coverage across the Rust workspace. Download `lcov.info` from the `rust-coverage` artifact or view the report on Codecov. To reproduce it locally with the same prerequisites, run

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version 0.9.4 --locked
cargo llvm-cov clean --workspace
cargo llvm-cov --workspace --locked --no-report
cargo llvm-cov --workspace --locked --no-report -- --ignored
cargo llvm-cov report --workspace --lcov --output-path target/lcov.info
cargo llvm-cov report --workspace --fail-under-lines 80
```

### macOS tunnel helper tests

Run the helper contracts from the repository root on macOS:

```sh
cargo test --locked -p moth-tunnel-helper
python3 -B -m unittest discover -s crates/moth-tunnel-helper/tests/macos
```

The regular CI runs these unprivileged contracts on pushes and pull requests. They cover authenticated descriptor handoff, child descriptor isolation, journal recovery and UDP receipt validation.

The **macOS helper acceptance** workflow runs the nine real-utun interruption and cleanup cases on a disposable macOS runner. The installation job also exercises package upgrades, authenticated service access, the pinned engine and interrupted tunnel sessions. A path filter triggers these jobs for changes to the tunnel implementation or its build on `main`. To qualify another revision, dispatch the workflow on its branch with `gh workflow run macos-utun.yml --ref BRANCH`. Check the **Verify host route, echo and cleanup** step for process, route and labelled UDP delivery results. The workflow installs checksum-pinned Xray and uses the runner's administrator access.


For the controlled dual-stack peer, console restoration drill and operation-by-operation privilege measurements, see the [macOS rig qualification procedure](crates/moth-tunnel-helper/tests/macos/RIG.md).

The project pins its development toolchain in mise.toml. The product baseline, architectural decisions and platform research describe the supported scope and the evidence for recovery behavior. [Product baseline](docs/baseline.md) · [Decision records](docs/adr) · [Research plan](docs/research.md)
