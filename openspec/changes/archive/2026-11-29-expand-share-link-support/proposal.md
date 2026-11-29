# VLESS and Trojan share-link compatibility

## Why

The importer accepts a narrow VLESS subset. A Trojan server that works as JSON cannot currently be imported from its share link.

## What Changes

- Publish a versioned compatibility matrix and use one decoder for standalone imports and subscription members. Cover both credential forms, transport settings and explicit rejection of unsupported combinations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `connection-profiles` — VLESS and Trojan share-link compatibility
- `subscription-refresh` — Mixed VLESS and Trojan subscription membership

## Impact

Use the repository engine baseline Xray 26.11.9. Track VLESS URI semantics against [XTLS discussion 716](https://github.com/XTLS/Xray-core/discussions/716) and Trojan conventions against [XTLS/libXray](https://github.com/XTLS/libXray). These are import targets awaiting fixture verification.
