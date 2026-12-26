# Terminal dashboard

Run `moth` in an interactive terminal. The highlight follows the cursor.
The active marker follows the running profile revision. Editing or removing
a saved profile leaves the running session intact. The `>` cursor and
`[active]` marker remain visible without color. Set `NO_COLOR=1` for monochrome.

The list shows the latest recorded HTTPS result and its age. Wide windows
also show total elapsed time when the daemon retains a matching successful
check. A blank duration means no matching measurement is available. Starting
a new check leaves the previous result visible until the check finishes.

| Key | Action |
| --- | --- |
| ↑ / ↓ or j / k | Move the highlight. |
| / | Search by name. Press Enter to finish typing. |
| Enter in the list | Connect or switch to the highlighted profile. |
| e | [Edit profiles](profiles.md) in your editor. |
| p | [Check HTTPS](diagnostics.md#https-verification) through the selected profile. |
| l | Read attempt logs. |
| Esc | Back out of search or logs, or cancel a verification started here. |
| d in the list, Ctrl-D in search or logs | Disconnect the proxy. |
| q in the list | Close the dashboard. The daemon keeps serving the session. |

A failed check can appear alongside a ready proxy. Compare the check time
and profile revision before acting on a result. While a system tunnel owns
the session, use [`moth tunnel down`](system-tunnel.md#disconnect-and-remove)
in a terminal before using proxy controls.
