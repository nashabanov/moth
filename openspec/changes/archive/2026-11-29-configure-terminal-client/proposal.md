# Terminal client TOML preferences

## Why

Display fields and keys are fixed. The client has no settings file that supplies a default share link for startup.

## What Changes

- Load a user TOML file for session fields, keyboard bindings and a default launch URI. Support an explicit settings path and retain explicit CLI input precedence.

## Capabilities

### New Capabilities

- `client-preferences` — Terminal client TOML preferences

### Modified Capabilities

None.

## Impact

The private catalog is already TOML and `up --config` accepts Xray JSON. Keep client settings in a separate `settings.toml` beside the user catalog. Parse settings in the root binary and pass typed display and action values into the dashboard.
