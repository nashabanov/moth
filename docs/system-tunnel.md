# System tunnel

Use this mode for system traffic and DNS. For a single application, start with
the [local proxy](getting-started.md). Use the standalone CLI and its matching
helper. Disconnect an active proxy with `moth down` before switching modes.

## Setup

Run `moth tunnel setup` as the user who will connect. Setup requests administrator approval, verifies the staged helper against the build digest and registers `org.moth.tunnel` with system launchd. Repeating setup reconciles the installation or upgrades it to the matching package. Run `moth tunnel uninstall` before removing the package.

## Readiness

Use a [saved profile](profiles.md) on a network with working IPv4 and IPv6.
The profile's `tunnel_dns` selects the resolver. If you have no saved profile,
[create one first](getting-started.md#save-a-profile).

```sh
moth tunnel up office
moth status --json
```

Confirm `"tunnel": true` and `"phase": "connected"` together. Open a page
in an application without a proxy override to verify your path.

`moth tunnel up NAME` starts the pinned Xray 26.11.9 profile, verifies its outbound connection to the profile resolver and requests both IPv4 and IPv6 routes. Moth checks the system resolver, route ownership and HTTPS delivery to `connectivitycheck.gstatic.com/generate_204` over both address families before reporting readiness. These checks repeat during a session.

## Disconnect and remove

```sh
moth tunnel down
```

`moth tunnel down` cancels startup or disconnects and waits for cleanup. If another runtime owns the tunnel, run the command in the original runtime. An older helper may require `moth tunnel setup` to confirm inactivity. After an interrupted uninstall, repeat setup to restore admission or repeat uninstall to finish removal.
Check ordinary connectivity afterwards. The helper stays installed across
sessions. Before [removing the package](installation.md#removal), stop the
daemon and uninstall the helper. If the outcome is uncertain, follow the
[recovery steps](troubleshooting.md#common-problems).

## Limits

The dual-stack rig exercised macOS 26.7.2 (25G332) and 26.7.3 (25G342), arm64, with Xray 26.11.9. Other OS builds, Intel Macs and physical Wi-Fi roaming remain unverified.

Review [route change limitations](troubleshooting.md#known-limitations)
before running another VPN or changing networks.
