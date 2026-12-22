# First connection

This example connects one app through a local proxy on an Apple silicon Mac.
For system traffic and DNS, follow the [tunnel guide](system-tunnel.md) after saving a profile.

## Check the installation

[Install the CLI](installation.md), then run these commands from the shell you will use to connect.

```sh
moth --version
xray version
```

Check that the first Xray on PATH is 26.11.9. The daemon inherits its launch environment.
If you changed PATH with a daemon already running, see [troubleshooting](troubleshooting.md#common-problems).

## Save a profile

Run `moth edit` in a terminal. Add the following table and replace the entire
example URL with a trusted share link. The example host cannot serve traffic.
Moth stores credentials in plaintext in owner-only files.

```toml
[profiles.office]
url = "trojan://synthetic@proxy.example.invalid:443"
```

Save and close the editor. Moth validates the whole document. If an entry fails,
correct it before continuing. See [profiles](profiles.md) for a local JSON example.

## Connect an app

1. Run `moth up office`. The user daemon starts automatically.
2. Copy the reported proxy protocol, address and port into the application's proxy settings.
3. Run `moth status` to confirm local readiness and `moth ping office` to test HTTPS delivery.
4. Open a destination in the app. Ping uses the selected profile directly, so it cannot confirm the app's settings.

If a step fails, inspect `moth logs office` and compare the stage with
[common problems](troubleshooting.md#common-problems).

## End the session

Clear the application's proxy setting and run `moth down`. To stop the daemon
as well, use `moth daemon down`. Both affect other clients sharing the session.

Next time, run `moth` to [choose a profile from the dashboard](terminal-dashboard.md).
