# Troubleshooting

Start with [status, ping and logs](diagnostics.md). If the daemon is unreachable, use the inspection steps below. For a known failure, go to [common problems](#common-problems).

## Recovering after an interrupted daemon

After an interrupted session, `moth daemon up` preserves an unreachable socket. An explicit `moth up NAME` can replace it when Moth verifies the socket against its private lock record and acquires the lock. Older records require an exact device number match, which can fail after a reboot. If Moth reports unknown state, inspect the endpoint before retrying. Do not remove files by name alone.

If the control socket is unreachable, Moth cannot report the proxy state. Inspect the private runtime directory, using the configured `MOTH_RUNTIME_DIR` when set.

```sh
runtime_dir=${MOTH_RUNTIME_DIR:-"$(getconf DARWIN_USER_TEMP_DIR)moth"}
ls -ld "$runtime_dir" "$runtime_dir/control.sock"
lsof -nP -a -U -- "$runtime_dir/control.sock"
```

Check the directory and socket types, owners and permissions. Compare any live socket holder with the Moth daemon you started or with the service owner's records. A filename, executable name, PID or free advisory lock alone cannot establish ownership. If evidence remains inconclusive, leave the entry in place and contact the operator responsible for the service. Once that operator resolves the verified conflict, explicitly retry the original `moth up` command.

If startup reports an occupied proxy port or cannot verify its listener, inspect TCP listeners on the configured port. Substitute your local inbound port for 1080.

```sh
lsof -nP -a -iTCP:1080 -sTCP:LISTEN
```

Compare the loopback address and port with your inbound configuration and confirm which service owns the listener. If ownership is unclear, leave it running and consult the responsible operator. After the owner resolves the conflict, run `moth up NAME` again. From a second shell, run `moth status --json` and confirm that `phase` is `connected` and `ready_at_unix_ms` has a value.

If a session worker exits unexpectedly, the daemon checks its process group and private snapshot before recording cleanup. For a tunnel it also checks the system helper. While resources remain outstanding, inspect `moth status --json` in the original runtime. Wait for any other active tunnel to finish, then retry `moth tunnel down` or `moth down` for the affected session. A replaced snapshot requires inspection by its owner. Preserve any unrelated replacement.

## Common problems

| Symptom | Next check |
| --- | --- |
| Connected but requests fail | Confirm the app uses the reported endpoint. Run `moth ping NAME` for a fresh HTTPS check. Compare the timestamp with `moth logs NAME`. A failed check can also mean the check destination is inaccessible. |
| Missing or incompatible Xray | Check `command -v xray`. If found, check `xray version` for 26.11.9. An incompatible first executable takes priority over Homebrew. Otherwise [check the keg](installation.md#homebrew) and repair a missing dependency with `brew reinstall nashabanov/moth/moth-xray`. Archive and source CLIs need Xray on PATH. Stop the old daemon with its matching client before restarting from the corrected shell. |
| Older daemon or menu | Use the matching client to drain the old session before restarting. Do not replace files under a live daemon. |
| Cleanup incomplete | Read `moth status --json` and inspect outstanding resources. Once the conflict is resolved, retry `moth down` for a proxy, `moth tunnel down` for a tunnel or `moth daemon down` for shutdown. A successful status read can still report a failed session. |
| Tunnel setup or uninstall outcome unknown | Keep the CLI and helper together. Inspect `launchctl print system/org.moth.tunnel`, the job plist and protected directory. Have the administrator match any registered image to the known installation. Only after confirming ownership, retry the same operation once with the matching CLI. Stop on ambiguity or repeated failure. |

After uninstall, check that the launchd job, `/Library/LaunchDaemons/org.moth.tunnel.plist` and `/Library/PrivilegedHelperTools/org.moth.tunnel` are absent. Verify ordinary connectivity before removing the package. Do not delete privileged files manually.

## Known limitations

**Tunnel route changes.** Moth watches for changes that can divert traffic. Three route replacement trials on macOS 26.7.3 passed after a fix. Monitoring cannot guarantee that every packet is blocked during concurrent changes. Avoid competing VPNs. Stop sensitive traffic before changing routes. Check tunnel status and ordinary connectivity after disconnecting. Do not rely on continuous traffic isolation during a route change.

The [dual-stack trials](https://github.com/nashabanov/moth/blob/main/crates/moth-tunnel-helper/tests/macos/RIG.md) cover macOS 26.7.2 and 26.7.3 on Apple silicon with Xray 26.11.9. Tests on macOS 27.0.1 cover local workflows. Full routing on that build, Intel, physical Wi-Fi roaming, sleep, reboot and competing VPNs remain unverified for this release.

Moth does not automatically reconnect. A daemon crash can leave an unreachable control socket. The proxy worker requests cleanup on loss of its daemon. Simultaneous loss of both processes may require operator intervention. Never identify a survivor by PID or filename alone.
