# Using Moth

| Command | Purpose |
| --- | --- |
| `moth` | Open the profile list. |
| `moth edit` | Add, rename, change or delete profiles in an editor. |
| `moth up [NAME]` | Connect, switch, or choose a saved profile inline. |
| `moth down` | Disconnect the proxy and leave the daemon running. |
| `moth daemon up` | Start the user daemon without connecting or changing the active session. |
| `moth daemon down` | Disconnect, wait for cleanup and stop the user daemon. |
| `moth ping [NAME]` | Verify a saved profile, choosing interactively when the name is omitted. |
| `moth logs [NAME]` | Read the latest attempt or retained attempts under a historical name. |
| `moth status [--json]` | Inspect the current daemon session. |

## Connect from the terminal

Move with the arrows or j/k. Press / to search, Enter to finish typing, then Enter to connect. The highlight follows the cursor. The active badge stays with the running session. Press e to edit, p to verify, l to open logs, d to disconnect and q to close. In search and log views Ctrl-D disconnects the proxy. While a system tunnel owns the session, run `moth tunnel down` in a terminal before using proxy controls. Escape backs out of those views or cancels a verification initiated by this interface. Closing the interface leaves the daemon serving the current session.

`moth up NAME` starts the daemon automatically. Interactive `moth up` does so once you confirm a profile. You can also run `moth daemon up` before saving your first profile. Repeating either daemon command succeeds if Moth can confirm the requested state.

`moth daemon down` also cancels pending work and disconnects an active system tunnel. The privileged helper stays installed. If cleanup fails, inspect `moth status`, resolve the reported problem and retry `moth daemon down`. Interrupting the command stops waiting while accepted cleanup continues. The next connection can start the daemon again.

The daemon checks local listener ownership and reports its actual endpoint. Selecting an unchanged active profile keeps its session. Confirming another profile preflights it before draining the old session. A startup failure after the old session has drained can leave the proxy disconnected. Read the attempt log for the failing stage.

## Verify and inspect

`moth ping office` sends one TLS-verified HTTPS HEAD through office to `https://connectivitycheck.gstatic.com/generate_204`. A 2xx response proves that request reached the destination. Redirects and certificate failures fail verification. Allow 10 seconds for the request, up to 30 seconds including isolated startup, and a separate cleanup deadline. An inactive profile receives a temporary loopback port. One verification runs at a time. The result records elapsed time and completion for the exact revision tested. Repeat the command for a fresh observation. For a batch, invoke ping once per name and collect each exit status.

Inspect `moth logs office` after a failed start or disconnect, even after the daemon exits. Private local history retains up to 32 attempts, 64 events per attempt and 1 MiB total. Stages include local validation, readiness, verification and release. Safe classifications from Xray appear alongside lifecycle events. Credentials and raw engine output stay out of the journal.

Scripts should pass names explicitly. Piping the interactive editor, selector or dashboard gives usage guidance and exits 2. Successful results use stdout, progress and errors use stderr. Operational failures exit 1. Interrupting a CLI connect or disconnect stops waiting and leaves accepted daemon work running. Inspect status before retrying. Interrupting ping requests cancellation and waits for cleanup. SIGINT and SIGTERM during those waits exit 130 and 143 respectively when cleanup succeeds. Losing the client leaves accepted work bounded by daemon deadlines.

`moth status --json` returns one versioned object. Read `phase`, `name`, `profile` (captured ID and revision), `generation`, `endpoint` and `ready_at_unix_ms` for the session. An optional `verification` contains its attempt, measured revision, completion time, elapsed milliseconds and outcome or failure. A successful status read exits zero even when the session phase is failed. An unreachable daemon reports a diagnostic on stderr.

## System tunnel

Run `moth tunnel setup` as the user who will connect. Setup requests administrator approval, verifies the staged helper against the build digest and registers `org.moth.tunnel` with system launchd. Repeating setup reconciles the installation or upgrades it to the matching package. Run `moth tunnel uninstall` before removing the package.

`moth tunnel up NAME` starts the pinned Xray 26.11.9 profile, verifies its outbound connection to the profile resolver and requests both IPv4 and IPv6 routes. Moth checks the system resolver, route ownership and HTTPS delivery to `connectivitycheck.gstatic.com/generate_204` over both address families before reporting readiness. These checks repeat during a session. `moth tunnel down` cancels startup or disconnects and waits for cleanup. `moth status --json` exposes the active tunnel owner with `"tunnel": true`. The dual-stack rig exercised macOS 26.7.2 (25G332) and 26.7.3 (25G342), arm64, with Xray 26.11.9. Other OS builds, Intel Macs and physical Wi-Fi roaming remain unverified.
