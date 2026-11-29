# Profile latency measurements

## Context

The root client resolves direct targets from validated profile inputs. The dashboard receives the direct measurement effect from the root composition layer. Via-proxy reuses the generation-owned HTTPS HEAD check and its TLS validation. [Happ ping methods](https://www.happ.su/main/dev-docs/ping)

## Goals / Non-Goals

Expose TCP, ICMP and via-proxy measurements in `moth ping` and as explicit dashboard actions. Show the method, elapsed milliseconds and a timestamp or a short failure.

## Decisions

Default to TCP for the selected saved profile. Time connection establishment with a monotonic clock. ICMP measures one echo round trip after name resolution. Both have a ten-second total budget including DNS. Via-proxy requires an explicit HTTPS origin and the matching active generation. Keep direct results client-local, keyed by ID, revision and method. Cancel direct work on exit, close sockets and reap any ICMP helper. Permit one outstanding measurement per client and no automatic retry.

## Risks / Trade-offs

Direct measurements can terminate at a CDN edge. Label each method, report unavailable ICMP permissions and preserve the current connection.

## Command examples

```sh
moth ping --profile "$profile" --method tcp
moth ping --profile "$profile" --method icmp
moth ping --profile "$profile" --method proxy --origin https://example.org
```

The dashboard offers the same method choices for the highlighted profile. Prompt for the origin when the operator chooses via-proxy. A direct result belongs to the selected revision even if the cursor subsequently moves.
