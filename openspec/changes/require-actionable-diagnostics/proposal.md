## Why

A rejected Trojan gRPC link can tell the user which line to edit, which parameters conflict and what each expects. A malformed profiles document or a rejected JSON reference can still leave the user guessing which setting to change.

## What Changes

- Require every human-facing error to locate the failure as precisely as the available safe evidence permits, explain the violated rule or failed operation, and give a concrete correction when known.
- When the cause is uncertain, describe what Moth observed and give the next meaningful check when available.
- Apply this contract to profile TOML, VLESS and Trojan links, and referenced Xray JSON. Preserve useful detail through to the user.

## Capabilities

### New Capabilities

- `user-diagnostics` defines the system-wide contract for explaining failures to users.

### Modified Capabilities

- `connection-profiles` specifies what users need to locate and correct rejected profile inputs.

## Impact

Profile validation in moth-profiles and moth-xray, and human-readable errors in the CLI, dashboard and logs. Existing privacy, publication, protocol support and machine-output contracts continue to apply.
