# Design

## Context

The user daemon arbitrates between a proxy controller and a tunnel controller. A separately installed launchd service can outlive both. The tag workflow automatically creates a draft and both Homebrew formulas fetch the tag directly. See [scope](proposal.md).

## Goals / Non-Goals

Trace every reported outcome to the responsible owner and a second observation. Keep a single candidate identity across test, install and release. Exclude automatic reconnection, orphan heuristics, new diagnostics, protocol work, subscription support, new UI, coverage changes and privileged baseline tests.

## Decisions

1. Reuse the current loopback barriers and Mac/Linux rig. A synthetic exit can prove ordering but cannot prove physical wake, Wi-Fi movement or system DNS restoration. For 0.1.0, defer the physical sleep, roaming and reboot trials. Verify DNS restoration and controlled gateway changes on the isolated rig. Keep sanitized run records under docs/ after review with links to exact revisions and commands.
2. Treat loss of control as unknown. Separate daemon instance, generation, profile revision and verification attempt. A successful local negotiation cannot establish remote delivery. Compare old results, new receipts and the actual route. Preserve ambiguous resources and escalate to their owner. A scripted deletion or a successful retry alone cannot close a leak.
3. Separate readiness for a tag from permission to publish. Require every feasible check first because the public tag itself enables formula installation. Fetch the RC tag from GitHub and compare the peeled commit with the reviewed SHA. Use temporary candidate formula pins and retain the upstream engine checksum. Record local substitutions separately from public stable resolution. Verify draft bytes after tagging because a rebuild can differ.
4. Use existing deadlines and cleanup retries. If a violation reproduces, first run a failing deterministic contract, fix the smallest responsible boundary and repeat the affected independent trial. Preserve ADR 0005, pure transitions and explicit effects. Seek separate review for any changed public contract.

## Helper replacement after unload

The launchd job can disappear while its process still owns the service directory lock. Setup and rollback keep the installation lock and wait for exclusive access to that directory after unloading the job. Poll only lock contention every 25 ms for up to five seconds per handoff. Release the directory lock before bootstrap so the next service can acquire it. Removal keeps exclusive access through cleanup. A failed replacement follows the existing rollback path. An incomplete rollback preserves the recovery record for explicit inspection.

## Proxy ownership after daemon loss

The original daemon could die with a live engine, listener and snapshot. One unprivileged worker per proxy generation now owns the runner and its files. This costs an extra process for each active or staged generation and keeps the original child handles available after daemon loss. PID rediscovery cannot establish that ownership. The daemon still owns admission, generation selection and explicit HTTPS checks.

A private socket carries the input, preflight decision, lifecycle events and stop signal. Startup allows 33 seconds including a three-second exchange and the existing version, validation, handoff and probe budgets. Updates have a three-second write deadline. Parent EOF cancels staging or requests drain with two stop attempts of up to six seconds each. A live daemon waits for its worker. No automatic reconnect or socket scavenging occurs.

The runner retains the snapshot handle and compares device and inode before unlinking. A mismatch blocks cleanup until the owner resolves it and retries. This check cannot exclude a hostile rename between check and removal. Independent worker death and simultaneous loss of both processes remain unqualified. Use matching clients for the new tunnel history records.

## Risks / Trade-offs

- Sampling gaps → record ordering and classify ambiguous intervals as inconclusive. Avoid broader isolation claims.
- Historical fixtures invoke retired CLI verbs → reuse their barriers with named profiles and current status, leaving archives immutable.
- Accidental disruption → isolate each runtime, retain console recovery and stop on unexplained drift. Never use a daily machine for destructive drills.

## Migration Plan

No data migration. Retain a known compatible package and private catalog backup for qualification. On failed replacement, stop new work, inspect ownership and drain with the matching client. Restore the previous pair and matching setup only after verified release. Recheck delivery and catalog identity. If a tagged check fails, hold publication, record exposure and seek an owner decision on a corrected version. Never silently move a public tag.
