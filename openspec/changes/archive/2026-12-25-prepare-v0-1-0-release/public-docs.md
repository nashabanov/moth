# Public documentation plan · implemented draft

Review the [README](../../../../README.md), [installation guide](../../../../docs/installation.md), [changelog](../../../../CHANGELOG.md) and [draft notes](../../../../docs/release-notes.md). The CLI archive now includes five offline guides. Local archive Quick Start, saved-profile reinstall, recovery, the peer matrix and offline links passed. Public installation and final tag review remain open.

## README and Quick Start

Lead with the macOS use case, Apple silicon package scope and an explicit choice between an app-configured loopback proxy and a system tunnel. Keep a short Homebrew CLI path, a Homebrew menu link, the quick start, key safety limits and links. Move build commands, coverage, rig procedures, detailed TOML/JSON examples and compatibility evidence under docs/. Keep essential offline recovery steps or versioned links in the archive.

Proposed first connection after installation and checking Xray 26.11.9 on PATH

1. Run `moth edit`. Save a named table such as `[profiles.office]` with a trusted supported URL or private JSON file. The .invalid examples demonstrate syntax only. Credentials are plaintext in owner-only storage.
2. Run `moth up office` or select office in `moth`. Configure the application to use the reported proxy endpoint. Check `moth status` and `moth ping office`. Explain the fixed HTTPS destination, timing and difference between local readiness and reachability.
3. Run `moth down` and undo application proxy settings. Quitting the TUI or menu leaves the daemon running. Use `moth daemon down` for complete user shutdown.
4. Link a separate CLI-only system tunnel path covering admin setup, ordinary activation, dual-stack/DNS requirements, periodic checks and `moth tunnel down`.

**Reserved TUI image** — real sanitized profile list with highlight distinct from active revision.

**Reserved menu image** — real sanitized status item and menu with the same revision and measurement age.

Leave slots unpublished until actual captures are reviewed.

## Linked guides

- Installation/removal — use the tested D1–D5 sequences. Cover toolchain and PATH precedence, engine identity, checksum verification, clean launch, matching helper setup, bundled CLI location, replacement, rollback, removal and optional private-data retention. No instructions to disable platform protections.
- Compatibility — link docs/share-link-matrix.md as detailed source. Summarize VLESS/Trojan raw TCP, WebSocket, HTTPUpgrade, gRPC, XHTTP and mKCP by security mode. Keep REALITY to raw/gRPC/XHTTP. Explain explicit plaintext risks, compatible JSON restrictions, TCP-only local listener and untested rows. Separate import, peer delivery and tunnel evidence.
- Limitations and troubleshooting — distinguish unavailable control, failed verification, failed release, occupied port, missing/wrong engine, incompatible daemon and uncertain helper outcome. Preserve README socket/listener inspection and identity cautions. Provide mode-specific retry after inspection. Explain that a failed phase can have status exit zero. Document qualified OS/engine combinations, actual wake/roam limits and no automatic reconnect. Keep menu ZIP engineering material internal.
- Reconcile docs/baseline.md and docs/research.md with dated later evidence without overwriting historical reports. Verify links from both checkout and packaged README.

## Proposed CHANGELOG.md and first release notes

Use an unreleased 0.1.0 section until publication. Group named profile editing, explicit verification and logs, shared proxy lifecycle, macOS tunnel and optional menu under Added. Explain migration from pre-release builds, retired subscription commands, preserved static inputs and coordinated CLI/daemon/helper upgrades. Include only reproduced fixes and link outstanding limitations.

Draft opening for the release reviewer

> Moth 0.1.0 brings named Xray profiles to the macOS terminal and menu bar. Start a local proxy, check a profile with an explicit HTTPS request, or set up a system tunnel from the CLI. The menu bar companion is available through Homebrew.

Follow with the tested platform table, installation and removal links, pinned engine requirement, actual CLI archive name and verified checksum, migration notes, known limitations and recovery instructions. Confirm every statement against the final run before using this text. Omit synthetic metrics, public menu ZIP links and notarization claims.
