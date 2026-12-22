# Historical platform studies

The [isolated rig record](../crates/moth-tunnel-helper/tests/macos/RIG.md) covers later arm64 macOS 26.7.2 and 26.7.3 tunnel trials. Earlier studies below describe their own builds. Physical wake, Wi-Fi roaming and reboot remain unverified for release. Their prerequisites and pass criteria are in the [macOS platform acceptance specification](../openspec/specs/macos-platform-acceptance/spec.md). Record OS build, architecture, engine version, exact fixture, observed results and restoration evidence. An inconclusive result keeps the capability outside the supported scope.

| Investigation | Evidence to collect | Decision gate |
|---|---|---|
| Xray TUN on macOS | Inspect official tagged Xray source and platform build paths, then exercise a disposable tunnel on each candidate OS | Confirm packet transfer and teardown, or document unsupported combinations |
| Privilege separation | Map each proposed operation to documented Apple authorization requirements and prototype the smallest necessary helper | Demonstrate narrowly authorized operations and rejection of unauthorized clients |
| DNS and routing | Capture scoped resolver and route state before, during and after a fixture, including concurrent external changes | Restore only owned changes and preserve newer system state |
| Crash recovery (study complete) | [Crash matrix and ownership decisions](../openspec/changes/archive/2026-11-28-macos-crash-recovery/results.md) | Operator-assisted cleanup converged. Automatic reclamation of ambiguous resources remains unproven. |
| Network changes | Exercise interface loss and gateway changes during startup and active use | Detect stale evidence, bound recovery time and expose failure |
| Tailscale coexistence | Test both activation orders with split DNS and exit-node configurations, capturing route selection and teardown | Preserve intended name resolution and reachability for both tools or document conflicts |
| Xray compatibility | Inspect official tagged CLI source and test discovery, version parsing, validation, launch, SOCKS negotiation and stop against candidate releases | Publish only passing versions and a clear rejection path for unknown versions |

## macOS TUN and privilege separation — 2026-11-28

**Verdict for macOS 27.0.1 (26A434), arm64, Homebrew Xray 26.11.9:** the binary includes Darwin TUN and accepts a synthetic TUN configuration. Runtime feasibility and minimum privileges remain inconclusive. No disposable macOS VM or isolated test Mac with a controlled peer was available in this session. OrbStack is installed locally and its guests run Linux. [OrbStack architecture](https://docs.orbstack.dev/architecture)

### Tagged source and binary evidence

- The [Xray release](https://github.com/XTLS/Xray-core/releases/tag/v26.11.9) points to commit `676eaf6`. The [JSON loader](https://github.com/XTLS/Xray-core/blob/v26.11.9/infra/conf/xray.go#L25-L39) registers `tun`. [Handler.Start](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/handler.go#L112-L176) calls `NewTun` and starts the packet stack. The [Darwin build constraint and constructor](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L1-L22) select the implementation on macOS. Its native branch opens and configures a kernel-control socket, then installs configured routes at startup. The same Darwin source checks for an inherited tunnel descriptor before opening a new interface. In that branch Xray duplicates the descriptor and skips interface configuration and route installation. [Constructor and lifecycle](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L137-L222)
- The Homebrew formula builds `./main` from the v26.11.9 source archive. The Homebrew entry point is a shell wrapper. Its corresponding Mach-O arm64 executable reports `Xray 26.11.9 … Custom (go1.27.3 darwin/arm64)` and contains `tun.NewTun`, `DarwinTun.Start`, `DarwinTun.ReadPacket` and `DarwinTun.WritePacket`. The Mach-O SHA-256 was `d078e3636899f76db97064d07fdc0f3f27450ed72bc3ccd44974e7d61989d4d4`. This identifies the local Homebrew build.
- The config-only check returned exit 0 and `Configuration OK.` with the synthetic fixture below. The [CLI returns from test mode before starting the server](https://github.com/XTLS/Xray-core/blob/v26.11.9/main/run.go#L69-L92). The fixture check exercised config loading and handler initialization. It acquired no tunnel, installed no route and transferred no packets.

```sh
xray_binary=/opt/homebrew/opt/xray/libexec/xray
sw_vers
uname -m
file /opt/homebrew/opt/xray/bin/xray "$xray_binary"
shasum -a 256 "$xray_binary"
env -i "$xray_binary" version
strings "$xray_binary" | rg -o 'github.com/xtls/xray-core/proxy/tun\.(NewTun|\(\*DarwinTun\)\.(Start|ReadPacket|WritePacket))' | sort -u
printf '%s\n' '{"log":{"loglevel":"none"},"inbounds":[{"protocol":"tun","settings":{"name":"utun99","mtu":1500,"autoOutboundsInterface":""}}],"outbounds":[{"protocol":"blackhole"}]}' |
  env -i "$xray_binary" run -test -format json -c stdin:
```

### Candidate privilege boundary

The following expectations come from tagged Xray and published XNU source. The kernel source is a reference for expected checks. The ordinary-user outcome on the recorded macOS build remains unmeasured for every acquisition and release operation.

| Operation | Candidate caller and authority | Evidence to record on the test host |
|---|---|---|
| Open and connect the raw `utun` control socket | Fixture helper with superuser authority for the connect. XNU marks this control as privileged and checks the connecting credential. [Control registration](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/if_utun.c#L1544-L1554) [Credential check](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_control.c#L429-L437) | Record socket creation, control discovery and connect as separate steps. Capture the first denied operation and errno. |
| Assign fixture addresses and MTU | The same helper configures its new interface. Test each interface ioctl independently with an ordinary user and with the fixture helper to establish the required authority. [Xray interface setup](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L362-L376) [XNU MTU superuser check](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/if.c#L3788-L3795) | Record the result for MTU, IPv4 and IPv6 address setup and any route created by assigning an address. |
| Install the fixture host route | The same helper owns the exact route it installs. XNU requires a privileged routing socket for mutations and allows lookup on an ordinary socket. [XNU routing socket check](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/rtsock.c#L370-L377) | Record request and acknowledgement, then confirm the selected interface with an independent route lookup. |
| Transfer packets | An ordinary-user Xray process receives the one connected descriptor and closes its own copy. Its launcher must supply the descriptor explicitly. [Xray descriptor mode](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L137-L165) | Show the process UID, the selected route and a unique payload received and echoed by the controlled peer. Repeat without the fixture route as a negative control. |
| Stop and release | Reap the ordinary-user process and close its descriptor copies. The helper removes its route and closes its own interface descriptor. [Xray teardown](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L212-L222) [XNU control disconnect](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/net/if_utun.c#L2005-L2098) | Independently verify removal after normal stop and interruption after each acquisition. Keep ownership outstanding if release fails. Xray's native branch drops its route list after attempting removal, including on failure. [Route cleanup](https://github.com/XTLS/Xray-core/blob/v26.11.9/proxy/tun/tun_darwin.go#L638-L651) |

Executable permissions govern whether a binary can be launched. Administrator approval governs enrollment of a privileged service under [Service Management](https://developer.apple.com/documentation/servicemanagement/smappservice). Signing entitlements govern use of [Network Extension](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.networking.networkextension). Apple identifies Network Extension as the supported VPN API and discourages direct routing-table manipulation for production VPN apps. The experimental raw socket path and a packaged Network Extension provider require separate feasibility decisions. [Apple Network Extension guidance](https://developer.apple.com/videos/play/wwdc2025/234/)

### Fixture notes for future isolated acceptance

1. Supply a disposable macOS guest with a restorable snapshot or an isolated test Mac, a separate console and an echo peer reachable on the isolated network. Allocate a synthetic destination whose host route will point through the tunnel and give Xray a separate path to the peer so it cannot route its own outbound traffic back into the tunnel. Capture sanitized interface, route and resolver inventories and verify restoration before acquiring any experimental resource.
2. Run the acquisition matrix first with an ordinary user. If a helper is necessary, authorize only the fixture interface, destination and its cleanup. Exercise rejection of clients outside the declared identity policy, including a same-UID decoy if the policy distinguishes processes, and reject an out-of-scope destination. Keep the packet process and Moth session daemon under an ordinary user. Record the owner of each route and each descriptor copy.
3. Require the expected route and the peer's nonce-bearing echo within a bounded deadline. Exercise denial, normal stop and forced interruption after interface creation, configuration and route installation. Compare owned resources and unrelated decoys with the baseline after each case. Use the independent console to restore the guest if cleanup cannot be verified.
4. Update this verdict with the tested OS, architecture and binary hash, privilege results, delivery evidence and restoration evidence. Until those observations exist, this combination stays outside supported scope.

## Installed Xray compatibility run

This revision predates the retirement of subscription commands and the HTTP dashboard. See [development](development.md) for current tests.

On macOS 27.0.1 (26A434), arm64, all four opt-in tests passed against installed Xray 26.11.9 at product revision `7e7ff94`. Reproduce with `cargo test --locked -- --ignored --test-threads=1`. The real-engine lifecycle test exercised startup and stop. The peer fixture validated TLS, REALITY, Vision and XHTTP configurations, negotiated SOCKS, verified proxied requests and released its listeners. The other two workflows covered subscription refresh with a profile switch and the HTTP dashboard with session observations. Compatibility with other Xray versions remains unmeasured.
