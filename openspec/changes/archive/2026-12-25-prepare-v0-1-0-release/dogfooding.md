# Optional daily observations · outside v0.1.0

Use the candidate as primary proxy client for 5–7 actual days. Record build SHA, OS/build, architecture, engine version, channel, test dates and operator alias. Keep this separate from disruptive drills. Use ordinary workloads and a trusted profile. Do not record names, credentials, real destinations, configurations or raw logs.

- [ ] Each morning check idle status and baseline connectivity. Time a normal start from confirmation to verified readiness and then confirm delivery independently.
- [ ] Use CLI, TUI and menu across the period. Switch profiles and compare next refreshes with status and an explicit ping. Record confirmation-to-ready time on the same monotonic clock. Note natural wake/network changes.
- [ ] During a comparable quiet interval record duration, mode, CPU % and RSS MiB per daemon, Xray and open client using Activity Monitor or ps. Compare like stages. Record count changes in children, descriptors, listeners and private snapshots after drain. Explain persistent growth.
- [ ] Log every unexpected disconnect, stale or incorrect state, manual intervention, suspected leak and usability issue by client. Include trigger, expected/actual, timestamps, independent check, recovery steps, outcome and issue reference. Use zero only for observed absence and a dash for missing evidence.
- [ ] End each day with a controlled disconnect and check ordinary delivery, released listener and resource inventory. Record retained intentional resources separately.

| Day/date | Hours, mode and clients | Disconnects / status errors / interventions | Post-drain counts or leaks | Idle CPU / RSS and interval | Start / switch ms | Usability, recovery and evidence |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | | | | | | |
| 2 | | | | | | |
| 3 | | | | | | |
| 4 | | | | | | |
| 5 | | | | | | |
| 6 optional | | | | | | |
| 7 optional | | | | | | |

This optional exercise has no release gate. Recheck affected observations after a candidate change. No invented performance targets. Broken connectivity, false status or unmanaged resources require investigation.

Operator / reviewer / evidence / decision — pending.
