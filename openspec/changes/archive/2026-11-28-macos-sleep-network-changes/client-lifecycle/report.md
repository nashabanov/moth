# Detached checks and repeated Xray peer loss

Tested main revision `90dd7d0` with the installed Xray 26.11.9 on macOS 27.0.1 (26A434), arm64. This run used two real Xray roles. Moth managed a local SOCKS client, while the observer independently managed a VLESS peer. A TLS origin on loopback answered HEAD requests through that peer. Loss and restore stopped and recreated only the peer process owned by the observer. All ports were dynamically allocated on loopback. No host network or power settings were changed.

## Reproduce

```sh
cargo build --locked
python3 openspec/changes/archive/2026-11-28-macos-sleep-network-changes/client-lifecycle/run.py target/debug/moth --cycles 32
```

The runner imports the existing TLS barriers and Xray fixture helpers. It requires a macOS user environment with `xray`, `openssl`, `lsof` and `pgrep`, and permission to open local sockets. CLI and observer probes have bounded waits. The accompanying `trace.jsonl` records case outcomes, monotonic-clock durations in milliseconds, count-only descriptor and snapshot observations, and teardown assertions. The trace omits file paths, PIDs, ports, profile identifiers, TLS material, credentials and raw process output.

## Initiating client exits during a check

The origin first confirmed receipt of the TLS HEAD. Its response remained behind a barrier while the observer terminated the initiating CLI and confirmed its SIGKILL exit. Independent `status` still showed the old generation. No completed check was visible through `observe`. A second independent check returned a conflict and its dedicated origin never received a HEAD.

| Independent action | Result |
| --- | --- |
| Release the held origin response | The detached check published reachable on the original generation. A fresh check then succeeded. |
| Run `down`, then release the old response | Disconnected status showed no outstanding ownership. The old listener could be rebound, its process was gone, and the late response did not publish check evidence. |
| Run `switch`, then release the old response | The replacement reached a newer generation. Its evidence stayed empty after the old response and a fresh check published reachable on the replacement. The previous process and listener were released. |

These observations demonstrate that the daemon retains an accepted pending check after initiating CLI exit. Independent mutations remain able to settle it and fence its evidence by generation.

## Repeated peer loss and restore

Each cycle starts the session, proves an end-to-end request through the fixture, stops and reaps the exact peer child, rebinds its port and verifies the local SOCKS handshake is still available. An explicit check fails while the peer is absent. A new peer then starts on the same port and an explicit check verifies reachability. The same local engine PID, generation and readiness timestamp survive the outage. A profile switch must replace the local engine PID and generation, remove the old snapshot and release the old listener. A new check verifies the replacement. Down must drain the replacement before the next cycle.

PID observations are scoped to the dynamic SOCKS listener and corroborated with the foreground daemon's child list. The runner checks descriptor absence for old PIDs, confirms the daemon has no children after down, counts numeric entries from `lsof` and counts `moth-config-*` snapshots in the private directory. Counts are point samples after commands finish. They cannot rule out a transient resource high-water mark during a switch. Port checks confirm each owned listener can be rebound after release.

All 32 cycles completed. The explicit outage check returned `connection` in every cycle and its dedicated origin received no HEAD. The daemon had 11 descriptors both at the connected sample before the baseline check and at idle after down. Both local Xray generations had 7 descriptors while observed as listener owner. Every cycle verified release of both local Xray children and both SOCKS ports. Each active generation had one temporary config snapshot and every drained sample had zero. Both peer process instances released their port in every cycle. At final teardown, the foreground daemon exited normally, the control socket was removed, all origin ports could be rebound, and the private directory was gone.

| Interval, milliseconds | Minimum | Median | P95 | Maximum |
| --- | ---: | ---: | ---: | ---: |
| Up and subsequent status | 85.938 | 87.673 | 89.658 | 89.757 |
| Peer termination request to failed explicit check | 2018.802 | 2020.931 | 2022.533 | 2022.781 |
| Peer start to reachable explicit check | 38.774 | 44.976 | 46.075 | 46.264 |
| Switch command | 81.637 | 84.308 | 86.365 | 86.534 |
| Down command | 4.468 | 4.981 | 5.659 | 5.901 |

Peer-loss timing includes the exact peer's exit, rebinding its port, a local SOCKS negotiation and CLI completion. Restore timing includes process start, a port probe and the successful check. P95 uses the nearest-rank method. These samples characterize this loopback topology and build. They do not measure detection without an explicit check, actual system sleep, interface changes, remote network loss or restart of the local Moth-owned engine.
