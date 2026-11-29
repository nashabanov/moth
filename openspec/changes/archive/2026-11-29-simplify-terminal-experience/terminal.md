# Terminal examples

Examples show synthetic names, local addresses and illustrative timings. Progress and failure lines go to stderr. Results go to stdout. The editor operates on a private TOML draft.

```console
$ moth edit
Saved 2 profiles.
$ moth up office
Connecting to office…
Connected to office at socks5://127.0.0.1:1080
$ moth up office
Connecting to office…
Connected to office at socks5://127.0.0.1:1080
$ moth ping home
Checking home through https://connectivitycheck.gstatic.com/generate_204…
home · HTTPS request passed · https://connectivitycheck.gstatic.com/generate_204 · 830 ms total · just now
$ moth status
Connected to office at socks5://127.0.0.1:1080
$ moth down
Disconnecting…
Disconnected
$ moth up </dev/null
An interactive terminal is required. Use moth up PROFILE.
```

After an invalid edit, stderr might read “Invalid url at line 8. security: Moth supports only TLS with type=grpc.” An unsuccessful verification might read “home · Proxy connection or TLS verification failed · https://connectivitycheck.gstatic.com/generate_204 · 740 ms total · just now” Both exit 1.

```console
$ moth logs home
home · Connect · 2026-11-29 18:40:02 +03:00
18:40:02  Configuration accepted
18:40:02  Starting Xray
18:40:03  Proxy port occupied. Inspect the listener before retrying.
18:40:03  Cleanup complete
$ moth logs office
office · Connect · 2026-11-29 18:32:14 +03:00
18:32:14  Configuration accepted
18:32:14  Starting Xray
18:32:15  Local proxy ready at 127.0.0.1:1080
18:39:40  Stopping and releasing resources
18:39:40  Cleanup complete
```

### First launch

```text
Moth     No active connection
No saved profiles.
Press e to add your first profile in your editor.

e Edit profiles    q Quit
```

### Main view during isolated verification

```text
Connected   office   socks5://127.0.0.1:1080

  office     [active]    Passed 8 min ago
> home                   Failed 2 min ago

Checking home through https://connectivitycheck.gstatic.com/generate_204…
Esc Cancel check    d Disconnect    l Logs    q Quit
```

### CLI selector before a switch

```text
Connect to a profile       / Search
  office   [active]
> home

↑/↓ or j/k Move    Enter Connect    Esc Cancel
```

### Edited active profile in a compact window

```text
Connected to office
socks5://127.0.0.1:1080

> [active · edited] office   Unchecked
  home                       Passed 2m ago

Enter Connect   p Verify   / Search
e Edit   l Logs   d Disconnect   q Quit
```

### Reading history in the TUI

```text
home · Verify · 29 Nov 18:45 +03:00
18:45:00  Configuration accepted
18:45:00  Temporary SOCKS5 ready
18:45:00  HEAD https://connectivitycheck.gstatic.com/generate_204
18:45:01  TLS verification failed
18:45:01  Temporary engine and files released

↑/↓ Scroll    Esc Back    Ctrl-D Disconnect
```

From the list, l uses the highlighted name, or opens the latest attempt if there is no row. The active header persists when filtering hides its row.
