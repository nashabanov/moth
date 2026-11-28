# Profile catalog and activation

## Context

The current config reader accepts one self-contained loopback SOCKS inbound and one raw TCP VLESS or Trojan outbound. The v1 up request already carries immutable config bytes and their directory. The controller rejects conflicting up requests and owns drain and cleanup. The new switch operation must span preflight, drain and startup even if its CLI exits.

## Goals / Non-Goals

Deliver local profile management, explicit switching and manual subscription refresh together. Preserve existing config-file commands, automatic daemon startup for up and local readiness evidence. Leave login services, background refresh, arbitrary Xray JSON templates and 3x-ui administrative credentials outside the scope.

## Decisions

**CLI and storage.** Propose `profile add --config PATH --name NAME`, `profile import --stdin --name NAME`, `profile list`, `profile remove ID`, `subscription add --stdin --name NAME`, `subscription refresh ID`, `subscription list` and `subscription remove ID`. Registration stores the URL and returns its ID. Refresh populates the source. Imported secrets enter through files or stdin. Use generated safe labels for remote entries unless a display label passes a bounded allowlist. Lists expose IDs, labels and source membership. Errors identify stages and line numbers.

Store a versioned private catalog under the user's Application Support directory, separate from the temporary daemon endpoint. Propose one TOML document containing metadata, source URLs and validated input snapshots. Require owner-only directory and file permissions, a stable writer lock, bounded input and an atomic same-directory replacement. Sync staged data before publication. Reject unsupported schema versions and unsafe paths. Plaintext is accessible to the owning macOS user. Use injected directories in tests.

Catalog commands run locally while the daemon is offline. Writers re-read under lock. Fetch outside the lock and compare the source revision before committing. Manual entries carry opaque IDs. Within a source, match normalized connection fields privately, excluding the display label and order, and reuse the stored opaque ID. Changed connection credentials create a new entry. Keep source namespaces separate. Removing a subscription atomically removes its catalog entries. An active snapshot and its generation survive removal.

**Transport subset.** Reuse the existing JSON importer for supported VLESS and Trojan configs. For VLESS links, parse the authority, UUID, port and percent-encoded query into typed fields, then serialize through an allowlisted config builder. Default the generated inbound to TCP SOCKS5 no-auth on 127.0.0.1:1080. Report an occupied port using the existing lifecycle behavior. Limit the initial matrix to raw TCP/TLS, raw TCP/REALITY including XTLS Vision, and XHTTP/TLS with explicit host, path and supported mode. Reject unknown security-affecting fields, arbitrary XHTTP extra JSON and untested combinations. Extend the strict config reader alongside the generator. Pin synthetic golden fixtures and validate each claimed combination with the supported Xray executable. Record separate evidence for config acceptance, local readiness and an actual request through a controlled peer.

**Refresh.** Consume the subscription endpoint supplied by the user. Do not infer a panel path. The proposed subset accepts raw links and standard Base64 link lists. Ignore blank lines, skip recognizable unsupported schemes with an aggregate count, reject malformed VLESS entries and refuse an empty usable result. Deduplicate within the source. Apply proposed limits of 15 seconds per fetch, 2 MiB each for received and decoded data, and 1,000 entries. Require valid HTTPS, disable redirects for the first implementation, and retry only on a new explicit refresh. Fetch one response into a bounded buffer, parse and validate it completely, then reconcile. Use a local test server with a test trust root. The upstream raw feed is distinct from the panel's JSON and Clash formats. [3x-ui subscription documentation](https://github.com/MHSanaei/3x-ui/blob/main/docs/content/docs/en/config/subscription.mdx)

**Activation and IPC.** Keep v1 available for existing commands. Add versioned requests for profile up and switch, carrying an opaque profile ID, pinned revision, immutable input and context. Validate them over the existing private socket. Expose generation-associated profile ID and revision in an additive status field, nullable for config-file starts. Update identity atomically with lifecycle decisions. Profile up uses first-use bootstrap. Switch requires a running daemon and active session. An equivalent active profile revision returns the current snapshot.

**Switch transaction.** The daemon owns one outstanding switch. Resolve and validate the target through bounded engine version/config checks while the old session remains usable. Reuse an owned prepared snapshot for candidate launch. Serialize admission at the daemon, including v1 up/down and termination signals. A competing switch or up returns a typed conflict. Status remains readable. Down or termination cancels preparation, supersedes the switch and joins cleanup. Give each preparation helper and private file an owner, deadline and release obligation. Use the existing per-stage engine budgets and a bounded switch reply wait covering both cleanup and candidate readiness. A disconnected waiter never cancels accepted work. On old-session cleanup failure, retain the ledger and block launch. A target failure after confirmed drain leaves its actual failure visible. Recovery is explicit.

## Risks / Trade-offs

Profile switches can interrupt traffic after preflight because the old and new processes may need the same listener. An explicit switch has this interruption window. Cached credentials and URLs need private storage, redacted diagnostics and synthetic test fixtures. Provider format changes require fresh compatibility fixtures before expanding the accepted subset.

## Migration

Existing installations start with an empty catalog. Config-file up and v1 status remain usable. An older daemon receiving a new request must return a protocol error before changing session state. Document the orderly daemon upgrade path and how to recover the previous server with an explicit profile up after a failed switch.
