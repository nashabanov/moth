# Design

## Context

The root CLI loads settings before dispatch. Its numbered picker resolves catalog IDs. The dashboard has a separate action loop and accepts a measurement callback. Direct probes live in the root client. The proxied HEAD already supports verified TLS, SOCKS5 and HTTP, but requires the exact profile to be active. The daemon serializes switches and pins input before drain. Human status currently tries to recover a name from the live catalog. Most engine output goes to the null device. None of these paths provides durable per-attempt history. See [the surface inventory](inventory.md).

## Goals / Non-Goals

Preserve the controller's pure state transitions, generation-scoped effects and verified release. The public unit of choice is a saved name. Local readiness answers where to point an application. Verification answers whether one specific request traversed the chosen profile. Neither reading the list nor opening history initiates network traffic.

## Decisions

### One editable document, one commit

The editor handoff follows rainfrog's pattern of editing text in a familiar editor and returning to the terminal application. Both entry points invoke the same transaction. [Rainfrog keyboard reference](https://github.com/achristmascarl/rainfrog#keybindings)

The document is UTF-8 TOML. Its only top-level table is profiles. Each named table has exactly one string field. A map gives every command an unambiguous lookup and avoids list indices. Keep case-sensitive printable names up to 80 bytes, reject surrounding whitespace, control/format characters and URL-shaped names, and allow quoted keys for spaces or dots. Only render validated display names. Treat unsafe legacy names as unnamed until relabeled. Unknown fields and duplicate keys fail the entire edit.

```toml
[profiles.office]
url = "trojan://example-password@proxy.example.invalid:443"

[profiles."home lab"]
file = "home.json"
```

First use opens an empty valid template with a commented example. Resolve file paths relative to the Moth configuration directory (absolute paths also work). Require an owner-only regular file under trusted parents, with no symlink substitution, and the existing bounded, self-contained JSON schema. On save, capture exact bytes and original execution context. Re-reading a changed external file takes an explicit edit/save. This adds one field but preserves file-based users and enables lossless migration. A URL-only schema would require reverse-engineering links from compiled configurations.

Use the existing private Moth directory. Stage the document in a fresh 0700 directory with 0600 files. Launch the first nonempty VISUAL, EDITOR or vi with separate arguments (support quoted tokens and editor flags, no shell expansion). Supply only the draft path. Suspend raw mode and the alternate screen, wait for editor exit, restore the terminal even on spawn failure and refresh status on return. User has unlimited editing time. Nonzero exit discards the draft. Return validation category, field and line where available, never TOML excerpts. On validation failure offer to reopen the same private draft in the current editor transaction or discard it. Clean up the draft when the transaction ends. Editor-created backups outside this directory follow the user's editor settings.

Store the accepted snapshot in profiles-v1.toml, separate from legacy catalog.toml. Keep the document text (including comments), pinned inputs and private identities together in one versioned atomic store using the catalog's private lock/write/fsync/rename pattern. Materialize only the human document into the editor. Never hold the publication lock while editing. Recheck the base version under lock, reject stale saves and ask to reopen current data. Accepted snapshots remain usable after restart or rejection. A corrupt store disables profile-dependent actions and offers edit/recovery guidance. Session controls and history read their own sources. Bound storage using the current 1 MiB per input and 16 MiB aggregate catalog ceiling, including staged data. Report limits before commit.

Retain private IDs across edits to the same key, increment revision only for changed accepted input or execution context. Rename is remove plus add. A deleted and re-created name gets a new ID. Comments and table order cannot trigger reconnect. Capture display name and verified endpoint in daemon session state. Match active badges by ID and distinguish changed revision. Selecting an edited active entry explicitly reconnects. Removing or renaming it leaves the captured session visible. Pin selection by ID and revision, recheck before submission, and never reinterpret a highlighted row index after refresh.

### One activation, distinct cancellation actions

The root dispatches help, version, status, down and logs before profile loading. TUI status observation works even if profile loading fails. Bare moth, edit and omitted targets for up/ping require both stdin and stdout TTYs, usable terminal capabilities and a usable window. TERM=dumb fails promptly. An explicit name always bypasses selection. Empty interactive selection points to edit. Logs without a name reads the latest updated attempt, with an empty-history message and success if none. A supplied safe name filters retained attempts by captured spelling across renames, removals and name reuse. Sort matching groups newest first and each group's events chronologically. No match prints an empty result.

Under one daemon admission decision, activation pins the candidate, joins equivalent pending work or returns the already ready revision. Two differently named profiles with identical bytes remain distinct targets. Other pending lifecycle mutations return busy. A new ready target uses the existing switch path, including candidate preflight before drain. Low-level controller Up retains its conflict contract. No automatic rollback after a post-drain failure. Use the ready listener address supplied by the runner rather than the input default. Status shows the failed stage and logs identify the attempt.

| Action | Before admission | After admission |
| --- | --- | --- |
| Escape in selector | Cancel with no request | Selector already closed |
| Ctrl-C during CLI up/down | Stop waiting | Detach, print status guidance, no inverse operation |
| Ctrl-C during CLI ping | Abandon request if unsent | Cancel by attempt token and await bounded cleanup |
| Escape during TUI ping from list | Cancel this client's pending verification | Same targeted cancel, including isolated resources |
| q or Ctrl-C in the main TUI | Restore terminal | Detach. Admitted work has its own deadline |
| down or d | Cancel pending acquisitions | Drain primary and verification owners, then acknowledge |
| Lost IPC reply or client crash | Outcome may be unknown | Inspect status/history before retry. Never replay automatically |

Exit 0 denotes success including a reachable failed status, 1 an operational error, 2 bad usage/unsuitable terminal, 130 explicit CLI cancellation/SIGINT. SIGTERM detaches lifecycle waits and requests targeted ping cancellation when possible, then exits 143. Daemon enforces deadlines even for ungraceful client death. Print named stage transitions on stderr, line-oriented when redirected, with one concise outcome on stdout on success. Keep JSON stdout empty on query failure. Scrub parser errors before Clap can echo untrusted arguments.

### Verification and its owner

Recommend a single explicit HEAD to https://connectivitycheck.gstatic.com/generate_204 with normal hostname and chain verification, proxy-side DNS, no redirect, body, direct fallback, credentials or environment proxy substitution. Publish the destination in help, progress and result. Report total attempt elapsed time from admission through completion, including setup and cleanup, and retain request elapsed separately in history. The result is always historical (“passed 2 min ago”). Use “time unknown” if a clock jump precludes age. Edited profiles start with “unchecked”. No TTL can certify current connectivity. A destination outage fails this request only. A loopback HTTPS origin and fixture trust anchor substitute through an internal test seam only.

The daemon admits one verification at a time and returns busy without a queue. Borrow a verified active listener only for an exact revision and generation. Otherwise create a dedicated attempt owner with its own controller/runner, token, ledger, private working copy and loopback port. Reuse the validated outbound verbatim. Rewrite only the isolated copy's inbound port to an available ephemeral candidate, including for JSON profiles. Release the allocator socket immediately before launch and prove the child owns the listener and accepted connection with the usual protocol challenge. A bind race permits one fresh-port retry within the same deadline. Never probe through a foreign listener. Neither the temporary generation nor its endpoint becomes public session state.

Allow at most 30 seconds for setup plus request, including the existing 5-second preflight, 10-second readiness and 10-second HTTPS caps clipped to remaining time. Allow another 5 seconds for confirmed cleanup. Cancel by token on explicit request. Switch drains a borrowed check before replacement, an isolated check can finish independently. Down and daemon termination fence new work and drain both owners. Capture late acquisitions under their original owner. If release cannot be confirmed, retain the ledger, surface recovery through status/logs, allow retry down and withhold success. No implicit retry of a failed HTTPS request. For example, scripts can stop on first failure with `for name in office home; do moth ping "$name" || break; done`. A serial shell loop over named ping invocations provides explicit batch verification, per-profile outcomes and cancellation. Defer --all, multiselect and ranking.

### IPC and workspace responsibilities

Keep ADR 0005 edges. Root composes editor, launcher and presentation. moth-profiles owns atomic persistence, resolution and legacy conversion. moth-tui exports the small shared selector reducer and takes callbacks for editor/activation/verification/history. moth-core owns typed operation identity, pure transitions and outstanding logical resources. moth-xray owns private copies, child handles, ownership probes and bounded HTTPS effects. moth-daemon owns admission, safe events and private history storage. For offline reads expose a root-composed read-only history function from moth-daemon to both clients via a callback. No daemon dependency on profiles or TUI dependency on daemon. Avoid a new crate.

Version new verified-socket requests for activation, verify, targeted cancel and progress. Client supplies a pinned opaque input, safe name and revision. Daemon assigns the attempt token and returns admission before long effects. Separate status polling from command completion. Use bounded frame decoding and existing peer checks. Keep legacy status v1 fields and semantics for scripts, with additive nullable captured name, endpoint and pending/cleanup details as needed. Local readiness and verification remain independent. Older daemons may still serve compatible status/down. Reject unsupported mutations with explicit drain/upgrade guidance before sending secret input, never start a competing daemon.

### Attempt history

Persist a private local journal independent of profile validity and runtime socket lifetime. The daemon is the sole writer for admitted attempts. A client-side rejection before admission (including invalid saved input) may write a separate bounded local rejection record via the same private store lock, without creating a daemon. Correlate by opaque attempt token, captured safe name, revision, kind and readable local time with offset. A session's stop and cleanup append to its originating attempt. Record whether verification was requested. Render immutable typed events, safe stage and suggested action. CLI and TUI render the same projection.

Keep at most 32 attempts, 64 events per attempt, 512 bytes per event and a 1 MiB encoded store ceiling. Evict oldest completed groups first, reserve capacity for pending and terminal outcomes, coalesce repeated events and mark omissions. Use bounded atomic writes under a short lock. On journal reopen after a crash, label attempts without a terminal event as incomplete. An incomplete record never establishes live ownership or authorizes cleanup. On storage failure keep lifecycle/cleanup responsive, expose history unavailable and never claim a missing record succeeded. Never persist arbitrary Xray strings. Drain stderr with bounded chunks and bounded line recognition, map recognized engine categories (e.g. bind conflict) to static messages, discard all unrecognized text. Disable capture if safe classification is unavailable. Limit event emission independently of pipe draining. Never log input, raw paths, URLs with user data, peer payloads or parser snippets.

### TUI interaction

Use one list view and a bounded log reader. The list reducer tracks visible rows, highlighted key/revision, independent active snapshot, pending token/stage, revision-keyed previous observations and derived enabled actions. Recover the latest completed result per exact revision from bounded attempt history, marking evicted or unavailable evidence unchecked. Read status on a separate bounded cadence during all in-app waits. Use native colors, whitespace, a text cursor and an explicit active badge. Scroll highlighted rows into view. Enter activates once. Search consumes printable letters, including q and d, as text. Enter accepts the filter and returns to list navigation, Escape exits search. During pending work reserve Ctrl-D as a disconnect shortcut in search and logs, and show it there. Also accept plain d in logs. In list mode d is always available when work can be drained. Escape closes logs/search before it can cancel a list-mode ping. q closes logs back to list and exits from list. External editing hands the terminal to the editor, during which another client can still inspect or disconnect. On return reconcile before enabling actions. At 40x12 retain state, endpoint, row marker, pending work and hints using multiple lines. Below that, prioritize state and quit/disconnect guidance and restore the prior selection on enlargement. See [wireframes](terminal.md).

## Migration Plan

On first edit with only a legacy catalog, read the supported catalog under its lock and prepare the editor draft. The old store retains compiled JSON and working directories, sometimes without origin metadata. Never reconstruct a secret URI from that JSON. Produce private self-contained JSON sidecars for validated manual and managed entries, referenced by file, with safe collision-free filenames. Keep the recorded original execution context in the internal pinned input during conversion and validate that it remains usable. Retain that context on later saves while the migrated reference is unchanged. Explain any unrepresentable context before commit. Use deterministic safe names and suffix duplicate labels in stable old-ID order. Preserve supported IDs/revisions during conversion when input and context match. List counts of imported static members and skipped source definitions. Never fetch a provider. Leave settings.toml intact and explain how to copy an intended default link manually.

Publish sidecars before the new store under private staging, recheck source version and target absence under lock, then atomically publish the new snapshot. Clean only provably owned orphan staging on retry. Failure, unsupported versions, unavailable contexts or cancellation leave the original bytes intact with guidance. An existing new store always wins, including an intentionally empty one. Editing an invalid migration draft may explicitly omit an entry after the user sees the reason. Rollback uses the preserved catalog/settings with the previous binary after explicit daemon drain and shutdown. New edits live separately and require manual transfer if rolling back. Never auto-stop a running old daemon.

## Risks / Trade-offs

- Using example.org would depend on a documentation domain for production service. Recommend a dedicated connectivity endpoint. A single public destination sees an explicit request from the proxy egress and can be unavailable. Disclose it before running ping. Owner approval requested for the proposed destination and HEAD success policy.
- Static migration copies create extra secret-bearing files. Private staging and exact-byte retention preserve compatibility. Owner approval requested for file references and static conversion of managed entries.
- An isolated Xray adds transient process ownership and a bind race. Require independent forwarding and cleanup evidence before shipping inactive verification. Batch remains sequential through the shell.
- Legacy capability purposes and README describe the shipped MVP. Update those descriptions and retire empty specifications only during accepted implementation/spec integration, preserving archived evidence and ADRs. This proposal changes the proposed baseline only.
