# Profile latency measurements

## Why

A user can check an active proxy with `check`, but cannot compare the network delay to saved servers before connecting.

## What Changes

- Expose TCP, ICMP and via-proxy measurements in `moth ping` and as explicit dashboard actions. Show the method, elapsed milliseconds and a timestamp or a short failure.

## Capabilities

### New Capabilities

- `profile-latency` — Profile latency measurements

### Modified Capabilities

None.

## Impact

The root client resolves direct targets from validated profile inputs. The dashboard receives the direct measurement effect from the root composition layer. Via-proxy reuses the generation-owned HTTPS HEAD check and its TLS validation. [Happ ping methods](https://www.happ.su/main/dev-docs/ping)
