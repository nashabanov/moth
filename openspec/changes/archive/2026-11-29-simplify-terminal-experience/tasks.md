# Tasks

Start each behavior change with one failing observable test, record the expected failure, implement the minimum and rerun green before refactoring. Owner review covers the destination, file references and static migration policy in design.md before implementation starts.

## 1. Editor and legacy data

- [x] 1.1 Introduce the named document and private snapshot in moth-profiles. Test empty/template, quoted names, invalid combinations, permissions, symlink rejection, byte limits, atomic save, unchanged revision, rename and delete/recreate. Exercise the existing compatible link matrix through the new input.
- [x] 1.2 Implement pinned JSON file references. Test relative paths, changed or missing originals, exact bytes and working context, revalidation on save and rejection of a partially invalid document.
- [x] 1.3 Implement editor handoff and concurrent draft publication. With a fake editor in a PTY, add, modify, rename and remove profiles, check VISUAL/EDITOR priority, editor failure, invalid-save correction and stale-writer rejection. Document the template and permissions.
- [x] 1.4 Implement migration and document rollback. Compare original bytes before and after duplicate names, managed/static members, old missing origin, invalid input, permissions failure, interruption and repeat migration after intentional deletion of all new profiles. Verify original contexts and secret-free summaries.

## 2. Session control and history

- [x] 2.1 Extend verified IPC and captured session identity. Test compatible legacy status/down, unsupported admissions, bounded frames, authorization and polling status while effects block. Document machine fields and upgrade procedure.
- [x] 2.2 Unify named activation in daemon admission. Drive deterministic sequences for identical ready input/revision, same bytes under different names, changed revision, joined starts, preflight rejection, failure after drain, concurrent switch/down and late acquisitions. Assert process counts and endpoint ownership.
- [x] 2.3 Build bounded private attempt history and offline reader. Test concurrent groups, read after daemon exit, rotation, truncated data, write failure and terminal outcomes. Document retention, lookup by historical name and no-history output.
- [x] 2.4 Record validation, launch, ready, failure, verification, stop and release stages. Inject synthetic secrets, control codes, paths and long Xray lines into recognized and unknown diagnostics. Assert none reach stdout, stderr, TUI or disk history and shutdown finishes during a flood.

## 3. Explicit verification

- [x] 3.1 Exercise the active-revision HTTPS request with instrumented loopback origin, peer and test CA. Assert proxy-side resolution, actual receipt, timing and failure for redirect, invalid certificate, direct-only reachability and stalled response. Document what a pass measures.
- [x] 3.2 Add one daemon-owned isolated check. Use two distinguishable peers sharing a configured local port. Maintain live traffic through A while verifying B, observe B at the origin, preserve A's generation and endpoint, and inventory released processes, sockets, helpers and files.
- [x] 3.3 Drive cancellation/deadlines through preflight, spawn, readiness, request and cleanup with controlled events. Cover late success, failed release and retry down, second ping busy, Ctrl-C, client loss, shutdown and down during borrowed and isolated work. Verify no stale result reaches a changed revision.

## 4. Public CLI and terminal list

- [x] 4.1 Replace the parser and output dispatch. Snapshot exact help/version, named invocation, removed commands/options, statuses 0/1/2/130/143, stdout/stderr, JSON and redaction including malformed arguments. Pipe each interactive-only entry point and assert no daemon/editor/UI launch. Update CLI examples.
- [x] 4.2 Implement the shared list reducer and keyboard selector. Test arrows, j/k, incremental search, literal action letters, confirmation, stale selections, empty results, cancellation, active badge and changed revision. Assert zero lifecycle calls while navigating.
- [x] 4.3 Replace the dashboard layout and action loop. Use Ratatui buffer assertions for 80x24, 40x12, tiny and restored sizes, color disabled, long names and changed/removed active entries. Confirm every displayed key invokes its documented action.
- [x] 4.4 Exercise progress with independent status polling and priority disconnect while starting, switching and verifying. PTY-test edit, log reading, Escape, q, Ctrl-C and terminal restoration. From another client confirm the session survives detach and appears on reopening. Document bindings.
- [x] 4.5 Run one multi-client workflow from empty state through edit, select, connect, edit active, invalid edit, reconnect, switch, inactive check and cancellation, failed startup, offline logs and down. Assert independent traffic, accurate screen text and retained history after exit.

## 5. Scope and release checks

- [x] 5.1 Remove retired CRUD/subscription operations, settings, direct probes, traffic samplers, unused dependencies and tests specific only to removed features. Rework shared fixtures and README, preserving migration readers, lifecycle, compatibility matrix and archived platform evidence. Compare help, docs, screens and shipped paths against inventory.md.
- [x] 5.2 Run cargo fmt --check, cargo build --locked, cargo test --locked and python3 scripts/check-workspace.py. Run the gated local-Xray compatibility and PTY workflows on their supported host. Record exact environment, independent receipt and cleanup, and distinguish deferred hardware evidence from verified tests.
- [x] 5.3 Reconcile capability purpose text and retired capability documents at spec integration. Verify that current release documentation has no live instructions for removed interfaces and strict OpenSpec validation passes. Retain historical archived proposals.

The implementation evidence and reproduction commands are recorded in [verification.md](verification.md).
