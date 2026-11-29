# Readable command output

## Why

Status prints Rust debug values and raw timestamps. Profile and subscription lists are difficult to scan interactively.

## What Changes

- Give lifecycle commands a short outcome line, group observation details, and align list columns on terminals. Preserve machine-readable forms and script-visible exit behavior.

## Capabilities

### New Capabilities

- `cli-presentation` — Readable command output

### Modified Capabilities

None.

## Impact

`src/main.rs` renders status and observations. `src/profile_cli.rs` writes tab-separated lists and bare IDs. Scripts in the README capture the ID on stdout.
