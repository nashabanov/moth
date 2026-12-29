# Changelog

## 0.1.2 (2026-12-29)

- The [shared tap](https://github.com/nashabanov/homebrew-tap) now owns the CLI, menu bar and pinned Xray formulae. The old custom tap has retired. [Move existing installations](docs/installation.md#move-from-the-old-tap) before upgrading.
- Homebrew updates require a verified pair of approved bottles. Xray stays at 26.11.9.

## 0.1.1 (2026-12-27)

- The dashboard separates selection from the active profile and aligns check results, elapsed times and ages. Set NO_COLOR to disable palette colors.
- The menu shows the active checkmark and last successful duration once. Hover for the original measurement time.
- Homebrew builds look for the installed moth-xray dependency when PATH has no executable Xray. An earlier incompatible Xray still fails validation.
- Startup guidance covers engine installation, version checks and profile configuration.
- The README now shows the dashboard and menu. Installation instructions distinguish Homebrew, archive and source builds.
- Homebrew can install prebuilt Apple silicon bottles for the CLI and menu bar on macOS Tahoe. Source builds remain available.

## 0.1.0 (2026-12-26)

### Added

- Named VLESS and Trojan profiles with private editor transactions and explicit switching.
- Shared local SOCKS5 and HTTP proxy sessions controlled from the CLI, terminal dashboard and optional macOS menu bar.
- Explicit HTTPS verification, versioned status, bounded attempt history and daemon shutdown.
- CLI-managed macOS system tunnel with an enrolled helper and dual-stack readiness checks.

### Fixed during stabilization

- After a proxy or tunnel worker exits unexpectedly, the daemon checks for remaining resources before confirming shutdown. If cleanup is incomplete, status and shutdown remain available for inspection and retry.
- Repeating `moth tunnel setup` restores access after an interrupted helper uninstall.
- Moth releases temporary Xray configurations before reporting readiness. New socket records let an explicit `moth up` recover a verified abandoned endpoint even if the mount number changes.
- A proxy worker drains Xray when its daemon connection closes. Cleanup preserves detected replacements of private snapshots.
- The dashboard directs tunnel shutdown to the CLI. Admitted tunnel attempts are recorded separately from proxy connections.
- CLI archive verification checks the exact filename and SHA-256 before extraction.
- The tunnel helper checks queued route conflicts together and signals loss before releasing its resolver. See [route change limitations](docs/troubleshooting.md#known-limitations).

### Migrating from development builds

Stop the previous daemon with its matching client before replacing it. Update the CLI and helper together. Repeat tunnel setup if enrolled. Review legacy profiles in `moth edit`. Provider entries become static references and original catalogs remain available. Subscription commands and direct configuration arguments from early builds are retired.
