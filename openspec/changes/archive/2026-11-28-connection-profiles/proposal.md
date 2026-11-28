# Connection profiles, switching and subscriptions

## Why

Moth can keep a connection alive across terminal invocations, but each start still requires a prepared Xray JSON file. Users need to keep several servers locally, choose one by ID and refresh a provider's server list without disturbing the running session.

## What Changes

- Persist named local profiles from supported Xray JSON or VLESS share links. List and remove them, start one with `up --profile ID`, and keep `up --config PATH` available.
- Add an explicit daemon-serialized `switch --profile ID`. Prepare the candidate before draining the current session. Return success only when the target is locally ready.
- Register subscription URLs and refresh on request. Support the 3x-ui raw share-link endpoint in plain and standard Base64 representations. Publish a complete validated revision atomically.
- Generate and contract-test a defined VLESS transport matrix, including REALITY, XTLS Vision and XHTTP, against the supported Xray version.

## Capabilities

### New Capabilities

- `connection-profiles` defines persistent profile identity, import, activation and switching.
- `subscription-refresh` defines source registration, reconciliation and failure semantics.

### Modified Capabilities

None. Profile activation uses the existing checked-startup and readiness contracts. Switching is a separate command from up, which retains its existing conflict semantics.

## Impact

Extend the existing CLI, local protocol, daemon admission logic and config validation in the single Rust package. Introduce private durable storage and bounded HTTPS fetches. The real-engine suite gains generated-config fixtures. Scheduled refresh, panel administration, automatic failover and remote reachability measurements remain outside this change.
