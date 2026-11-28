# Tasks

Apply the repository TDD rule to each observable contract.

## 1. Persist local profiles

- [x] 1.1 Start with a CLI test importing a synthetic JSON file, removing the source and reopening the catalog in a second process. Verify stable ID, saved bytes, directory context and redacted list output.
- [x] 1.2 Implement private versioned storage and atomic mutation. Test concurrent writers, interrupted publication, unsupported schema, permissions and preservation of the last good revision.
- [x] 1.3 Add profile listing and removal. Verify separate manual entries with duplicate labels remain addressable by ID and removing an entry leaves any captured generation input intact.

## 2. Import VLESS links and generate configs

- [x] 2.1 Test stdin import, canonical field parsing and sanitized failures for malformed authority, duplicate query parameters and unsupported combinations. Verify a failed import creates no entry.
- [x] 2.2 Add golden configs and strict reader round trips for raw TLS, REALITY with Vision, and XHTTP/TLS. Retain existing raw Trojan coverage. Reject unsupported nested config, transport and file-reference fields.
- [x] 2.3 Run separately selectable Xray 26.11.9 client/server loopback fixtures with synthetic credentials. Record version, config acceptance, local readiness, proxied request and teardown for each supported combination.

## 3. Activate and switch through the daemon

- [x] 3.1 Wire profile up, generation-associated ID/revision and the versioned IPC extensions. Test daemon bootstrap, equivalent profile up, v1 config-file clients and clean rejection by an older daemon.
- [x] 3.2 Drive the switch coordinator with deterministic events. Cover no-op switching, preflight failure with the original generation still ready, conflicting commands, client loss and down racing late completion.
- [x] 3.3 Integrate bounded preflight, drain and launch. Inject old-session cleanup and candidate startup failures. Verify one live session child, accurate status and explicit recovery through down or up.

## 4. Refresh 3x-ui subscriptions

- [x] 4.1 Add source registration, listing and removal with private URL input. Verify offline management, safe output and isolation between source-owned and manual profiles.
- [x] 4.2 Parse synthetic plain and Base64 3x-ui feeds. Test reorder, deduplication, label changes, mixed schemes, malformed VLESS, empty results and size limits.
- [x] 4.3 Exercise explicit refresh against a local HTTPS fixture covering success, timeout, redirect, TLS failure and oversized response. Verify bounded completion and unchanged catalog on failure.
- [x] 4.4 Race refresh against removal and another refresh. Verify atomic membership replacement, stable IDs for unchanged connections, stale-revision rejection and uninterrupted use of a removed active entry.

## 5. Verify the user workflow

- [x] 5.1 Run a multi-process scenario from import through profile up, subscription refresh, switch, status and down. Document supported formats, credential storage, interruption behavior and migration from config-file workflows.
- [x] 5.2 Run formatting, Clippy, locked build, baseline tests and installed-engine contracts on macOS. Confirm the fixture daemons, servers, private files and listeners are released.
