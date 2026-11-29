# Interactive profile selection and removal

## Context

Manual removal is implemented inline in `src/profile_cli.rs`. Managed entries belong to subscriptions. The dashboard already keeps selections by stable ID.

## Goals / Non-Goals

Add `up --pick`, `switch --pick` and `profile remove --pick` plus a dashboard remove action. Reuse existing direct-ID removal and catalog ownership rules.

## Decisions

Expose the catalog's checked remove operation in moth-profiles for both clients. Resolve selection by opaque ID after a user picks a labeled row. For destructive interactive actions confirm the label and ID, default to cancel, then recheck membership inside the atomic write. Active removal retains the daemon's pinned revision. Avoid opening a picker unless explicitly requested on a terminal.

## Risks / Trade-offs

Duplicate labels and concurrent refresh can shift rows. Show source and ID, preserve the selected ID, report a stale selection and require a fresh explicit action. On empty input show how to add a profile.
