# macOS crash recovery experiment

Run on macOS 27.0.1 (26A434), arm64, against Moth revision `38d656a`. The synthetic engine reports Xray 26.11.9 and speaks SOCKS negotiation on loopback. The experiment uses a disposable sandbox directory with a private runtime, catalog and temporary directory. It requires an unprivileged macOS environment that permits local Unix and TCP sockets. It exercises userspace supervision.

## Reproduce

From the repository root, run:

```sh
cargo build --locked
change=openspec/changes/archive/2026-11-28-macos-crash-recovery
PYTHONDONTWRITEBYTECODE=1 python3 "$change/experiment/test_recovery.py"
PYTHONDONTWRITEBYTECODE=1 python3 "$change/experiment/run.py" --binary target/debug/moth
```

The runner emits OS/build/architecture, stage names, inventory counts and normalized CLI outcomes. It asserts absence of the synthetic credential in captured CLI output, and does not publish raw CLI or engine output, paths, PIDs or socket addresses. Each case runs in a fresh 0700 directory. The observer's private manifest consists of directly spawned subprocess handles, fixture loopback ports, exact runtime paths and per-worker lease files. The worker holds a fixture-only advisory lease during its lifetime. The observer independently checks TCP availability and file and socket presence. It keeps its manifest separate from the candidate, which receives only observed identities and an optional earlier observation in the replacement tests.

Stage barriers are reported by the synthetic worker: validation begins after the snapshot is written, probe blocks before the expected SOCKS reply, successful `up` marks readiness, new validation runs while the old session is live, and `down` enters the engine's SIGTERM handler. Worker exit uses an explicit fixture command; daemon crash uses SIGKILL through the observer's directly owned subprocess handle. The observer stops any survivors through the fixture, waits for tracked processes and lease release, checks that selected ports no longer listen and removes its temporary directory. Workers have a 30-second self-exit deadline if their observer disappears. The harness avoids targeting processes discovered through PID, process name, command line or port.

## Observed outcomes

Counts below are engine, validation helper, TCP listener and snapshot after the in-flight request settled or its reply was lost. Every live-daemon case retained its socket and lock. Every SIGKILL case retained its socket and lock file, and the kernel released the held lock. In all five SIGKILL cases fresh `status`, `down` and `up` reported an occupied endpoint. Pending mutations returned an unknown outcome after reply loss.

| Stage | Worker exit at barrier | Counts | Daemon SIGKILL counts |
| --- | --- | --- | --- |
| Startup validation | Validation failed, status Failed | 0 / 0 / 0 / 0 | 0 / 1 / 0 / 1 |
| Readiness probe | Child exited, status Failed | 0 / 0 / 0 / 0 | 1 / 0 / 1 / 1 |
| Connected | Status Failed | 0 / 0 / 0 / 0 | 1 / 0 / 1 / 1 |
| Switch validation | Candidate failed validation, old session stayed Connected | 1 / 0 / 1 / 1 | 1 / 1 / 1 / 2 |
| Drain | Down completed, status Disconnected | 0 / 0 / 0 / 0 | 1 / 0 / 1 / 1 |

After worker exit, `down` reached Disconnected and a later `up` reached Connected in every case. The candidate identified file and Unix socket substitutions after an initial observation and preserved both replacements. A foreign same-user loopback listener remained reachable. PID reuse was modeled as the same PID with distinct start identities. The classifier detected the mismatch without signaling a process.

Three trials interrupted drain with SIGKILL and then started two successor daemons concurrently. The independent observer moved its stale control socket out of the way to test that branch. One daemon acquired the stable lock and reported Disconnected. While the old listener remained live, its successor failed readiness. Repeated observations preserved the ambiguous snapshot and detected the change in socket identity. The observer released its known orphan and removed its known snapshot. The successor then completed `up` and `down` and exited cleanly. The final service inventory in every trial had zero workers, listeners and snapshots, no control socket and one unlocked lock file. Temporary fixture files were subsequently removed by the observer.

## Decisions by resource

| Resource | Observable and independent identities | Decision and observed cleanup | Prerequisite or operator action |
| --- | --- | --- | --- |
| Engine | PID and process start identity are candidate observations. The observer separately tracks a fixture-owned barrier and lease. | Unresolved after daemon crash. A live daemon reaped its own exited child. An orphan survived and was released through its fixture control. | Verify provenance and require a termination primitive or supervisor that holds the same process identity through release. Report a possible orphan and preserve it when provenance is uncertain. |
| Validation helper | PID/start identity has the same limitations. The observer tracks a separate named stage and lease. | Unresolved after daemon crash. The validation helper survived SIGKILL and exited through the fixture; live supervision released its failed worker. | Include preflight helpers in ownership evidence and send no PID-based termination on ambiguous identity. |
| TCP listener | Local address and connection evidence. The observer tracks the port allocated to each fixture. | Operator-assisted. The listener disappeared with the engine, and the decoy remained reachable. The successor refused readiness while its port was occupied. | Identify the owning process independently. Report the conflict and leave a foreign listener in place. |
| Snapshot | File type, owner, permissions and device/inode; fixture inventory is scoped to its private directory. | Operator-assisted. Live supervision removed snapshots, while SIGKILL left them. Both an earlier file and its replacement stayed in place after classification. | Require a persisted generation association and replacement-safe removal before automatic unlink. Inspect the private temp location without reading or printing secret contents. |
| Daemon lock | Validated lock-file identity and successful acquisition, separately corroborated by the observer. | Reclaimable as a lock on the same inode. SIGKILL released it and one of two successors acquired it. The lock file persisted. | Reuse a validated stable lock inode. Verify inheritance and link replacement handling independently before extending the recovery protocol. A free lock carries no evidence about other resources. |
| Unix socket | Socket type, permissions, connection result and device/inode. The observer knows the directory and daemon it created. | Operator-assisted. A stale socket blocked clients. A substituted socket kept accepting connections. Only the independent owner moved its stale socket in the fixture. | Inspect the private runtime directory and verify predecessor ownership. Require identity-safe release before allowing automatic replacement. |

The candidate is observation-only. Even matching observed identities yield `release-unproven`; a metadata check followed by a separate signal or unlink leaves a race. Convergence here is verified after independent fixture cleanup. There is no evidence that a fresh daemon can safely terminate or remove an arbitrary predecessor's resources. The fixture does not measure durable write semantics, actual PID wraparound, OS restart, or the sub-intervals inside snapshot writes and socket bind/permission changes. The synthetic engine and one macOS build are the scope of these results.
