# Client-side Xray signal sample

Run on 2026-11-29, macOS 27.0.1 (26A434), arm64, Homebrew Xray 26.11.9, Moth 94d772d. Reproduce from repository root with local sockets and PTY available:

```sh
cargo build --locked
PYTHONDONTWRITEBYTECODE=1 python3 openspec/changes/add-network-diagnostics/research/observe.py
```

The existing profile peer fixture imports each synthetic link through the editor and forwards an HTTP GET through a client and separate Xray peer to a loopback origin. The research wrapper sets debug logging on the copied client config, captures both client streams privately and publishes only fixed substring-presence flags. The independent witness is curl receiving the expected origin body. Each case passed the fixture's child waits and port rebinds; the temporary directory and log buffers were closed. No diagnostic product code was involved.

| Profile | Client debug/access text present (case-insensitive) | Independent outcome |
| --- | --- | --- |
| Trojan raw REALITY | accepted, dialing tcp | Expected body and release |
| VLESS XHTTP REALITY packet-up | accepted, xhttp is dialing | Expected body and release |
| Trojan WebSocket TLS | accepted, websocket | Expected body and release |
| Trojan gRPC TLS | accepted, grpc | Expected body and release |
| VLESS HTTPUpgrade TLS | accepted, httpupgrade | Expected body and release |

These are stream-wide substring observations across one successful fixture per row. They identify candidates for a version-specific parser. They provide neither per-request correlation nor REALITY authentication timestamps. The installed executable also contains strings for an invalid REALITY connection, WebSocket/gRPC dial failure and unexpected EOF. Binary presence alone cannot establish the emitting side or conditions. Misconfiguration, peer refusal, stalled download and reset trials require a controlled trigger, an unaffected independent control and a version-specific transcript before a detailed event can be advertised. The baseline 28-row forwarding evidence is documented in the repository README. The five samples above measure visibility, not the pending extension matrix.
