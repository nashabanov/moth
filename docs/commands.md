# Command reference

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
| `moth tunnel setup` | Install or reconcile the privileged helper. |
| `moth tunnel up NAME` | Start a [system tunnel](system-tunnel.md) with a saved profile. |
| `moth tunnel down` | Cancel tunnel startup or disconnect and wait for cleanup. |
| `moth tunnel uninstall` | Remove the enrolled helper. |
| `moth --help`, `moth --version` | Print usage or the CLI version. |

## Connect or switch

`moth up NAME` starts the daemon automatically. Interactive `moth up` does so once you confirm a profile. You can also run `moth daemon up` before saving your first profile. Repeating either daemon command succeeds if Moth can confirm the requested state.

The daemon checks local listener ownership and reports its actual endpoint. Selecting an unchanged active profile keeps its session. Confirming another profile preflights it before draining the old session. A startup failure after the old session has drained can leave the proxy disconnected. Read the attempt log for the failing stage.

With `moth up`, use ↑/↓ to move or / to filter by name. Enter applies the filter.
Press Enter on the highlighted row to confirm. The `>` marks the selection and
`[active]` marks the connected revision. Esc or Ctrl-C cancels the selector.
For a persistent view, open the [dashboard](terminal-dashboard.md).

## Stop the daemon

`moth daemon down` cancels pending work and disconnects an active system tunnel. The privileged helper stays installed. If cleanup fails, inspect `moth status`, resolve the reported problem and retry `moth daemon down`. Interrupting the command stops waiting while accepted cleanup continues. The next connection can start the daemon again.

## Scripts and exit codes

Pass names explicitly in scripts. Read results from stdout and progress and
errors from stderr.

| Exit code | Meaning |
| --- | --- |
| 0 | The command succeeded. Check the phase in a successful status response. |
| 1 | An operation or transport failed. |
| 2 | Invalid usage, including a piped interactive editor, selector or dashboard. |
| 130 / 143 | SIGINT / SIGTERM interrupted a wait and any required cleanup succeeded. |

Interrupting a connect or disconnect stops waiting. Accepted work continues
under daemon deadlines. Inspect status before retrying. Interrupting ping
requests cancellation and waits for cleanup.

See [status fields and verification](diagnostics.md) for interpreting a result.
