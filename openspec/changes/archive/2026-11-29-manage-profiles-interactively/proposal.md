# Interactive profile selection and removal

## Why

CLI users copy opaque IDs from a list before starting, switching or removing a profile. Dashboard users have to leave the view to delete one.

## What Changes

- Add `up --pick`, `switch --pick` and `profile remove --pick` plus a dashboard remove action. Reuse existing direct-ID removal and catalog ownership rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `connection-profiles` — Interactive profile selection and removal

## Impact

Manual removal is implemented inline in `src/profile_cli.rs`. Managed entries belong to subscriptions. The dashboard already keeps selections by stable ID.
