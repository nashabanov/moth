# Checking a connection

| Question | Command | What the result means |
| --- | --- | --- |
| Is the proxy ready? | `moth status` | A connected proxy has a verified local listener. Use the reported endpoint in your app. |
| Can the profile reach the check destination? | `moth ping office` | A successful request verifies one destination at one moment. Other sites and apps can still fail. |
| What failed? | `moth logs office` | The recorded stages help distinguish a startup failure from a failed request or incomplete cleanup. |

## Status for scripts

`moth status --json` prints one versioned object. A successful read exits zero
even when the session phase is `failed`. An unreachable daemon produces a
diagnostic on stderr.

| Fields | Interpretation |
| --- | --- |
| `version`, `phase`, `generation` | Check the status format and session state before using an endpoint. A new generation can reuse the same name. |
| `name`, `profile`, `switching_to` | The session captures its own name, ID and revision. A switch target can differ from the serving profile. |
| `endpoint`, `ready_at_unix_ms` | For a connected proxy, use the actual listener and the time it became ready. |
| `tunnel` | When true, use the [tunnel readiness criteria](system-tunnel.md#readiness). |
| `verification` | Compare the check's own `profile` and `attempt` before using `elapsed_ms`, `completed_at_ms`, `outcome` or `failure`. |
| `failure`, `cleanup_failed`, `outstanding` | Inspect the fault and resources still held. A running session normally owns resources. |

Some fields are absent or null when unavailable. For example, a check of
an inactive revision can complete while the serving profile stays unchanged.
Use the checked revision when showing the result.

## HTTPS verification

`moth ping office` sends one TLS-verified HTTPS HEAD through office to `https://connectivitycheck.gstatic.com/generate_204`. A 2xx response proves that request reached the destination. Redirects and certificate failures fail verification.

Allow 10 seconds for the request, up to 30 seconds including isolated startup, and a separate cleanup deadline. An inactive profile receives a temporary loopback port. One verification runs at a time. The result records elapsed time and completion for the exact revision tested. Repeat the command for a fresh observation. For a batch, invoke ping once per name and collect each exit status.

## Attempt history

Run `moth logs` for the latest attempt. Inspect `moth logs office` after a failed start or disconnect, even after the daemon exits. Private local history retains up to 32 attempts, 64 events per attempt and 1 MiB total. Stages include local validation, readiness, verification and release. Safe classifications from Xray appear alongside lifecycle events. Credentials and raw engine output stay out of the journal.

See [troubleshooting](troubleshooting.md) for recovery steps and [exit codes](commands.md#scripts-and-exit-codes) for scripts.
