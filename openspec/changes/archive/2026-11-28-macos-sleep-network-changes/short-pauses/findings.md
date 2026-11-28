# Short pauses of a real Xray peer

The harness tests a separate, owned loopback Xray peer with `SIGSTOP` and `SIGCONT`. Moth, its managed Xray process, the TLS origin and the host stay active. The script confirms the peer is stopped using its process state and measures the pause from that confirmation to the resume signal. Each trial uses a dedicated TLS origin socket and one opaque request label. The origin records receipt independently, and the harness checks that the Moth CLI is still waiting at the resume barrier.

- **Before receipt.** Stop the peer before starting the check. Confirm that its dedicated origin has received nothing when the pause is about to end.
- **After receipt.** Start the check and wait for the origin to record its HEAD. Stop the peer, release the origin's 204 while the peer is stopped, and confirm the CLI is still waiting at the resume barrier.

The harness independently negotiates SOCKS5 and reads `observe` during every pause. It compares the in-flight snapshot with the preceding check and verifies that the final check result is visible in an independent observation. The fixture validates resource release and rebinds the proxy and peer listeners at teardown.

## Reproduce

From the repository root on macOS with Python 3, OpenSSL and Xray in PATH, run:

```sh
cargo build --locked
python3 openspec/changes/archive/2026-11-28-macos-sleep-network-changes/short-pauses/run.py target/debug/moth
```

The default is three repetitions per case. The script uses a private temporary directory and loopback sockets. Save stdout for a fresh JSONL trace. [Recorded trace](trace.jsonl)

## Results

All 18 trials completed on macOS 27.0.1 (26A434), arm64, Xray 26.11.9 and Moth revision `90dd7d0`. The harness timed the actual peer pauses at 1,001–1,005 ms, 5,001–5,006 ms and 9,002–9,005 ms, rounded to the nearest millisecond.

| Requested pause | Stage | Moth check elapsed (ms) | CLI elapsed (ms) | Resume signal to successful CLI result (ms) |
| --- | --- | ---: | ---: | ---: |
| 1 s | Before receipt | 1,003–1,007 | 1,014.8–1,021.8 | 8.5–11.7 |
| 1 s | After receipt | 1,012–1,014 | 1,019.3–1,024.4 | 1.2–4.1 |
| 5 s | Before receipt | 4,998–5,010 | 5,006.0–5,023.6 | 2.9–13.8 |
| 5 s | After receipt | 5,008–5,016 | 5,012.8–5,028.0 | 1.0–4.4 |
| 9 s | Before receipt | 8,998–9,009 | 9,010.6–9,018.4 | 3.4–10.5 |
| 9 s | After receipt | 9,010–9,014 | 9,018.0–9,022.2 | 1.1–3.2 |

CLI time is the harness interval from just before starting the trial to reading the result. In the before-receipt case it includes stopping the peer and confirming its state. Moth starts its own elapsed timer after CLI dispatch, which accounts for elapsed values slightly below the nominal pause in some trials.

- Before receipt, the first origin receipt followed the resume signal by 2.1–11.1 ms. After receipt, the origin wrote 204 while the peer was stopped, within 0.1–0.3 ms of the harness confirming the pause.
- The active generation and its startup readiness timestamp stayed stable. Every `observe` during a pause retained exactly the preceding check result, or no check on the first trial. Two of 18 sampled traffic snapshots reported a discontinuity. The remaining 16 did not flag one despite verified suspension of the peer.
- Every pending check succeeded after the same peer resumed, within Moth's ten-second deadline, without another `up` or `switch`. This complements the [earlier three full-deadline peer stalls](../peer-loss.jsonl), where checks timed out at roughly 10.01 s and the origins saw no HEAD. Together these runs show why a cached success, a traffic sample and a newly completed check should retain their separate timestamps and meanings.

The trial measures a paused process with intact loopback connections. It supplies no timings for host sleep, VM pause, interface loss or gateway failover.
