# Sleep and network transition findings

## Measured control

One no-transition control completed on macOS 27.0.1 (26A434), arm64, with Xray 26.11.9, Rust 1.99.0 and Tokio 1.54.1. Moth product revision was `38d656a`. The topology was a loopback Xray peer and an independently instrumented TLS origin on the working Mac. The full sanitized run is [control.jsonl](control.jsonl). See [protocol.md](protocol.md) for reproduction and the isolated-host trial design.

- Generation 1 reached `Connected` with a local readiness timestamp and untested end-to-end state. A separate socket negotiated SOCKS5 successfully.
- The dedicated control origin received exactly one HEAD. During a two-second response hold, `observe` returned generation 1 without a completed check and showed 1,793 received and 1,816 sent socket bytes without a discontinuity flag.
- The origin returned 204 and Moth recorded `reachable` with 2,023 ms elapsed. The corresponding interval measured outside Moth was approximately 2,028 ms on both monotonic clocks.
- `down` returned the session to `Disconnected` with no outstanding resources. The listener port could be rebound. The daemon exited cleanly and the private endpoint and config snapshot were removed.

## Measured cancellation without a transition

The same run used three additional TLS listeners with distinct opaque labels.

- Generation 2 reached the origin and held its HEAD while `down` drained the generation. The CLI returned cancellation before the origin released the response. The old listener could be rebound and the generation 3 snapshot started without a check result.
- Generation 3 reached a second origin and held its HEAD during `switch`. The replacement connected as generation 4, with no check observation. The previous listener could be rebound and the waiting check reported cancellation. After the origin attempted its late response, generation 4 still had no check observation.
- A separate client then negotiated SOCKS5 with generation 4. A fresh check to its own origin succeeded in 3 ms. Down drained the final generation, and its listener could be rebound.

The recorded origin response event marks a server-side write attempt or completion. A successful write after cancellation does not establish delivery to Moth. The switch trace verifies publication isolation and listener release with real processes on loopback. Changed-route recovery and restoration still need an isolated macOS rig.

## Peer outage within one generation

Three trials ran on the working Mac (macOS 27.0.1, build 26A434, arm64, Xray 26.11.9, Moth product revision `2261278`). Moth and the TLS origin stayed alive while the fixture changed only its separate loopback Xray peer. Each trial completed down, released its listener and removed the daemon endpoint and temporary snapshot. The no-transition control also passed again. [Sanitized three-trial trace](peer-loss.jsonl)

| Observation | Result in all three trials |
| --- | --- |
| Startup with the peer offline | Up returned successfully and a separate client negotiated SOCKS5. The local session was Connected. |
| Peer stopped after a successful HEAD | Observe still returned the exact earlier reachable result and timestamp. Its traffic sample had no discontinuity flag. A fresh check exited nonzero with connection failure and its dedicated origin received no HEAD. |
| Peer suspended with the TCP port still reachable | A fresh check timed out after 10.011–10.013 s measured outside Moth. Its dedicated origin received no HEAD. |
| Peer stopped after the origin received a HEAD | The origin attempted its 204 reply. Moth reported connection failure and observe recorded that outcome. The generation and startup readiness timestamp stayed stable. |
| Peer restarted at the same endpoint | The first fresh HEAD succeeded in the same session, without another up or switch. From peer launch to confirmation the three intervals were 45.2, 51.6 and 49.7 ms. From the first successful TCP port probe they were 7.7, 11.2 and 12.6 ms. |

For the dashboard, keep local readiness and the time and outcome of the last destination check independently visible. A cached success or an unbroken socket-counter sample can outlive the path that produced it. An explicit recheck distinguished a stopped peer from a reachable port with a stalled process and confirmed restoration without restarting the session. These trials measure process loss and stalls on loopback; recovery time on a physical network and observations after sleep remain open.

## Additional loopback findings

| Experiment | Observed outcome | User-visible implication |
| --- | --- | --- |
| [Short pauses](short-pauses/findings.md) | All 18 checks completed after the peer resumed from a 1, 5 or 9 second pause. The client observed success within 13.8 ms of resume. | A check can remain pending for most of its deadline while the dashboard still shows the previous result. |
| [Two HTTPS origins](origin-failures/README.md) | All 14 checks agreed across CLI and TUI for SOCKS5 and HTTP. Both 503 and 302 produced response, a failed TLS trust check produced connection, and a held HEAD timed out. The healthy origin remained reachable. | A failed destination check describes one request. Local readiness and the last destination outcome can legitimately differ. |
| [Initiating client disappears](client-lifecycle/report.md) | The accepted check continued after the CLI exited. A second check received a conflict. Down and switch settled the previous generation and prevented a late publication. | Retrying a check immediately after closing its client can encounter a check still in progress. |
| [Repeated loss, restoration and drain](client-lifecycle/report.md) | In 32 cycles the original local engine survived peer loss until switch. Both generations released their listeners and children. Each drained sample had zero temporary configurations and 11 daemon file descriptors. | On this fixture an explicit check confirmed recovery after restarting only the peer. Median time from peer launch to confirmation was 45 ms. |

## Transition and freshness matrix

| Transition | Evidence and limits | Recovery |
| --- | --- | --- |
| No transition | Local readiness, origin receipt and generation-scoped check agreed. A pending check and a traffic sample varied independently. | No recovery needed. |
| Peer process stopped or stalled | Local readiness persisted, the cached success survived peer loss and a fresh check detected the failure. | First fresh success 45–52 ms from peer relaunch on loopback. |
| Physical sleep/wake | Deferred to the [future hardware acceptance scenario](../../diagnose-daemon-recovery/specs/session-observations/spec.md). | Unmeasured. |
| Interface loss/restoration | Unmeasured. The existing readiness timestamp records startup proof. A fresh probe would be required to measure the restored path. | Unmeasured. |
| Gateway replacement | Unmeasured. A new route can change peer reachability without changing loopback readiness or generation. | Unmeasured. |

The working Mac was the only available host. No independently recoverable Mac was configured in the available host inventory and no VM controller was available on PATH. Power state and host network configuration were left untouched. The matrix records hypotheses and code-derived invariants for the remaining trials.

A follow-up proposal should use the transition measurements to decide whether to preserve an observation as historical evidence, invalidate it, or prompt for a fresh explicit check. If same-generation late completion can overwrite freshness, evaluate associating operations with the network state under which they began. Measure the time to fresh local negotiation and origin delivery before defining recovery behavior. Positive socket counters alone give no continuity guarantee across an unobserved interval.
