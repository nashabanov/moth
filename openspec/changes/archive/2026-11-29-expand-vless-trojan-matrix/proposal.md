# Expand VLESS and Trojan profile compatibility

## Why

A provider can export a working Xray profile that Moth rejects because a single connection setting falls outside its 28 verified variants. Users need to know which links they can paste into the editor and which settings prevent a connection on the supported engine.

## What Changes

- Extend the versioned import matrix to cover client-exported gRPC modes, WebSocket early data, XHTTP options, VLESS Encryption, TLS and REALITY verification settings, and additional transport/security combinations.
- Inventory the fields in the upstream VLESS convention and the Trojan exporters used as references. Document each field's spelling, defaults, applicable combinations and evidence for support or exclusion.
- Validate equivalent local JSON and generated configurations consistently. Preserve existing profile revisions and link defaults.
- Require a successful connection to a compatible loopback peer for each advertised combination and publish reproducible evidence alongside the matrix.

## Capabilities

### New Capabilities

### Modified Capabilities

- `connection-profiles` extends the versioned import matrix and its acceptance criteria.

## Impact

The implementation affects `moth-profiles`, `moth-xray`, the profile peer fixture and the README compatibility tables. The engine baseline is Xray 26.11.9. Status gains the transport value `kcp`. Update the CLI and daemon together for mKCP sessions because earlier clients reject unknown transport values. The catalog format and lifecycle requests retain their existing representations.
