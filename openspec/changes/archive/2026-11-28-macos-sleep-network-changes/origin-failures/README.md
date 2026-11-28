# Destination checks against two HTTPS origins

This loopback experiment compares Moth CLI and TUI observations while origin A remains healthy and origin B returns different failures. It uses a real Xray 26.11.9 client supervised by Moth, a separate Xray VLESS peer, two TLS origins on distinct ephemeral ports and a private daemon runtime. The same fixture runs once with a SOCKS5 inbound and once with an HTTP inbound. The test uses no interface, gateway or sleep transition.

Run from the repository root on macOS with Python 3, OpenSSL and Xray 26.11.9 on PATH.

```sh
cargo build --locked
python3 -B openspec/changes/archive/2026-11-28-macos-sleep-network-changes/origin-failures/run.py target/debug/moth
```

The output is a sanitized JSON Lines stream. Each check asserts the CLI exit code, the daemon observation, and the connected generation, local-readiness timestamp, protocol, outcome and check timestamp rendered by a fresh TUI in a PTY. The PTY fixture checks that the TUI restores terminal settings on quit. Failures return exit 1 and the generic CLI diagnostic `Destination check failed.` while preserving the error classification in JSON and the dashboard. Successful checks return exit 0 and an elapsed value.

| Case | Both proxy modes | Independent origin evidence |
| --- | --- | --- |
| A returns 204 | `reachable` | A receives one HEAD. |
| B returns 503 | `response` | B receives one HEAD. |
| A checked again while B still returns 503 | `reachable` | A receives one HEAD. |
| B returns 302 pointing to A | `response` | B receives one HEAD. A receives neither a TLS session nor a HEAD. |
| B presents a certificate outside the fixture trust store | `connection` | One rejected TLS handshake and no HEAD at B. |
| B accepts HEAD and holds the reply | `timeout` | The HEAD reaches B. The CLI exits around the ten-second deadline. |
| B restores the trusted certificate and accepts a new HEAD with 204 | `reachable` | B receives one fresh HEAD. |

The generation, local readiness timestamp and connected phase remained stable throughout each protocol's sequence. The dashboard starts at `Untested` on the next generation and displays the latest explicit check as shared by the daemon. The individual failures cannot tell a dashboard user which destination was checked. The CLI and TUI expose the same coarse categories, including `response` for both 302 and 503, and `connection` for the observed TLS failure. These outcomes alone do not identify a need for reconnection.

The harness searches CLI stdout and stderr, the PTY stream and the reconstructed session screen for the fixture host, redirect marker, Xray credential, private directory and certificate/key markers. The saved trace carries case labels, classifications, timings and counts. It shows both generations draining with no outstanding resources and the private daemon endpoint disappearing. The run covers one fixture on macOS 27.0.1 (26A434) arm64. See [results.jsonl](results.jsonl) for measured timings and receipt counts.

## Same-generation reply after timeout

On revision `7e7ff94` the extended fixture ran 16 explicit checks across SOCKS5 and HTTP. In both modes origin B received a HEAD and held its 503 response past the client deadline. After the timeout, a new check to A returned reachable in the same generation. Only then did B attempt its late response. Five independent observations over the next second retained the exact newer result and timestamp. The barrier records a server-side write attempt; delivery of that write to the timed-out client is unknown. The subsequent fresh check to B succeeded and both sessions drained. [Extended trace](late-response.jsonl)
