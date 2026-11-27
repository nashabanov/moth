# Research backlog

All entries are open. Conduct platform experiments later on an isolated, recoverable macOS test system. Record OS build, architecture, engine version, exact fixture, observed results and restoration evidence. An inconclusive result keeps the capability outside the supported scope.

| Investigation | Evidence to collect | Decision gate |
|---|---|---|
| Xray TUN on macOS | Inspect official tagged Xray source and platform build paths, then exercise a disposable tunnel on each candidate OS | Confirm packet transfer and teardown, or document unsupported combinations |
| Privilege separation | Map each proposed operation to documented Apple authorization requirements and prototype the smallest necessary helper | Demonstrate narrowly authorized operations and rejection of unauthorized clients |
| DNS and routing | Capture scoped resolver and route state before, during and after a fixture, including concurrent external changes | Restore only owned changes and preserve newer system state |
| Crash recovery | Kill child and supervisor separately at each acquisition and release boundary in a disposable environment | Prove orphan identification and convergence without touching unrelated processes or routes |
| Sleep, wake and network changes | Suspend and resume with interface and gateway changes during startup and active use | Detect stale evidence, bound recovery time and expose failure |
| Tailscale coexistence | Test both activation orders with split DNS and exit-node configurations, capturing route selection and teardown | Preserve intended name resolution and reachability for both tools or document conflicts |
| Xray compatibility | Inspect official tagged CLI source and test discovery, version parsing, validation, launch, SOCKS negotiation and stop against candidate releases | Publish only passing versions and a clear rejection path for unknown versions |
