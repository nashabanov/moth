# Reproduction protocol

## No-transition control

From the repository root on macOS, use Python 3 with the Darwin clock constants, OpenSSL and Xray on PATH.

```sh
cargo build --locked
python3 openspec/changes/archive/2026-11-28-macos-sleep-network-changes/control.py target/debug/moth
```

The harness starts a real Xray peer, dedicated TLS origins and a foreground Moth daemon on loopback. It creates a private temporary runtime, catalog, configuration and certificate. Each HEAD has a dedicated TLS origin socket and an opaque request label. The trace covers one successful held HEAD followed by held-HEAD cancellation during down and switch, plus a successful replacement check. It emits JSON lines and requires no system sleep or network reconfiguration. Save stdout as the run artifact. Use the event sequence and assertions to compare runs. Exact times and socket byte counts vary.

## Isolated transition rig

Use a recoverable macOS guest or test Mac with local console access and a separate controlled peer and HTTPS origin reachable through its test network. Keep observer access to the peer and origin independent of that Mac. Set up two test gateways reachable on the same interface, with a known path from each to the peer. Capture a restore procedure for the original interface, default route and peer route. Verify that the test path has no viable alternate interface, route or VPN. Save network evidence as sanitized route and link state for the test path. Record OS build and architecture, Rust and locked Tokio version, Moth revision and Xray version. The source for the clock names and suspend behavior is [Apple Mach time](https://developer.apple.com/documentation/kernel/mach?changes=_3_2%2C_3_2).

Use UTC on both hosts to correlate events and record clock synchronization uncertainty. On the Mac also sample uptime-only `CLOCK_UPTIME_RAW` and sleep-inclusive `CLOCK_MONOTONIC_RAW` before and after each barrier or operation. Keep the observer running throughout the transition to timestamp peer reachability and origin delivery. Use a distinct test hostname or listener for each HEAD attempt, with a matching trusted test certificate. Use an opaque ID in the report and keep raw Moth configs, credentials, request destinations, packet contents and raw engine output out of saved traces.

For every trial, record expected phase, readiness timestamp behavior, check state, generation, outstanding resource kinds and the expected reachability before applying a transition. Upload only the sanitized snapshots and evidence. Run paired no-transition trials on the same rig with the same stages and hold times. Verify the external path before every transition trial.

## Barriers and deadlines

| Stage | Barrier or action | Expected control evidence |
| --- | --- | --- |
| Startup | Start `up` asynchronously. Capture `Connecting`, child/probe ownership and the exact trigger stage before the transition. Treat a missed barrier as inconclusive. If necessary use a test-only launcher or protocol barrier and record the instrumentation separately. | Ready only after independent local protocol negotiation and daemon socket attribution. `Connected` has readiness time and untested end-to-end state. |
| Active | Wait for `Connected`, a live local negotiation, and one successful HEAD receipt and response. Sample `observe --json` before the trigger. | Stable generation, readiness time and check timestamp. Socket samples are timestamped and can be absent until a row appears. |
| Pending HEAD | Start a new check against a unique origin listener, wait for the origin receipt signal, and hold its response across the transition. Record CLI response and daemon observation independently. | The previous check remains visible or the latest check is unset until the new operation completes. The origin returns 204 after explicit release. |
| Local verification | Independently negotiate SOCKS5 on a new loopback connection. When testing HTTP, repeat the local HTTP challenge and confirm listener ownership. Read `status --json` and `observe --json` separately. | Ready and reachability observations describe separate events. No network delivery is inferred from a successful loopback negotiation. |
| End-to-end verification | After the trigger, send distinct fresh HEADs and compare origin arrival logs, TLS result and the generation snapshot. Keep origin arrival, origin response and client success as separate events. | Verified 2xx matches the correct test listener and one current-generation result. |
| Cleanup | Run `down`, confirm an empty ownership list, child reaping and listener rebind. If using `switch`, record both generations and check that replacement observations start without the old check or sample. | No stale result can be attributed to a replacement generation. |

Use a 5 s awake-time bound to observe a startup/receipt barrier, at most 2 s per independent local probe and 10 s for each Moth check. Record any IPC, controller, readiness or network timeout separately. Sample state immediately after the network transition and at 1 s intervals for up to 30 s of awake time, with an external sleep-inclusive watchdog or console recovery deadline. Record first successful local negotiation, first matching fresh origin receipt and first fresh client success separately. If any bound expires, record elapsed time and the last evidence; the run gives only a lower bound for recovery beyond that point.

## Transition cases

Run each row at least twice per stage, with a paired control. Keep external watchdog and recovery access available before changing a link or route.

| Trigger | Stages | Independent trigger evidence |
| --- | --- | --- |
| Interface loss and restoration | Startup, active, pending HEAD | Interface link state and actual selected route. Test with the original interface restored. |
| Gateway replacement with interface up | Startup, active, pending HEAD | Selected route to the peer changes while link state stays up. Verify the alternate gateway and rule out fallback. Test with the original gateway restored. |

For link and gateway changes, exercise both orderings of a held response and `down` or `switch`. For completion before the command, prove that the old observation was published first. For completion after drain begins, require a `Disconnecting` phase or instrumented drain barrier, then release the response and check cancellation and resource ownership. When testing `switch`, use a distinct profile against the same controlled peer and wait for the new generation before doing a fresh check. Use a separate `status` client to verify responsiveness during each race. An ordering without its barrier evidence is inconclusive.

After every changed-network run restore the recorded original network, verify its route and link state and repeat fresh local and end-to-end checks. Summarize attempt counts, missing barriers, timing ranges and any retry or recovery commands in the findings.

## Peer loss and restoration on the working Mac

Use the same prerequisites as the no-transition control. Run the following from the repository root. Each invocation uses a fresh runtime and ephemeral certificates and ports.

```sh
python3 -B openspec/changes/archive/2026-11-28-macos-sleep-network-changes/control.py target/debug/moth --peer-loss
```

The peer is a separate Xray process on loopback. Only the fixture-owned peer is stopped or paused. Moth, its supervised Xray and the TLS origin remain running. Each check targets its own origin listener. Start Moth with the peer stopped, bring the peer up for a baseline HEAD, stop it and compare local negotiation and the cached check with a fresh HEAD. In a separate interval, suspend the peer process while its TCP listener remains bound, observe the explicit check deadline, then resume the peer. Finally stop the peer after another origin has received a HEAD but before it releases its reply. Restart the peer on the same port and measure the first successful explicit check. End with down, port rebind and daemon cleanup.

The recovery interval starts immediately before launching the replacement peer. A second interval starts when the harness has verified a TCP connection to its port. Both end when the fresh CLI check succeeds and its origin receipt is confirmed. These are single-client loopback timings. Physical interface and gateway changes require the isolated network rig.
