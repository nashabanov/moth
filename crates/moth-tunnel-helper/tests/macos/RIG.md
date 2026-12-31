# Qualify a recoverable macOS rig

Task 1.1 uses an ordinary-user process on a disposable Mac, a second machine on an isolated dual-stack segment, and a console outside the tested network. Supply a serial, hypervisor or local physical console where the operator can inspect and restore the Mac if both peer routes fail. Keep the runner's management interface separate from the test link.

## Hosted measurements

Dispatch `gh workflow run macos-utun.yml --ref BRANCH`. The workflow records sw_vers, architecture, UID, Xray version and executable SHA-256. The hosted inventory probes ordinary DNS delivery and reports the IPv6 default and any configured off-tunnel IPv6 resolver receipt. An exit status of zero for this inventory means the measurements ran. Full qualification requires the console exercise below.

The authority trial builds the helper's Darwin address adapter as a temporary library and calls the same ioctls under the runner UID on a real, held utun. It compares creation and deletion of the fixture addresses (including the kernel-created /32) with the helper's elevated operations, observes live addresses and route state, and checks restoration after all FD copies close. It also measures MTU changes and IPv6 alias add/remove on the fixture utun. The subprocess receiving an FD over SCM_RIGHTS runs as the ordinary user. Process invocations have bounded deadlines; the worker checks final interface, route and resolver inventories.

## Independent console and controlled delivery

1. Save a snapshot or identify a tested console restore procedure. Record Mac model/architecture, OS build, checkout revision, `xray version`, `shasum -a 256 PATH_TO_XRAY`, and the ordinary UID. Assign the peer one reachable IPv4 address and one reachable IPv6 address on the isolated link. Allow TCP and UDP port 40771 from the Mac. Both commands below run from the repository root.
2. On the peer, run `python3 -B crates/moth-tunnel-helper/tests/macos/rig.py peer PEER_IPV4 PEER_IPV6`. On the Mac, run `python3 -B crates/moth-tunnel-helper/tests/macos/rig.py qualify PEER_IPV4 PEER_IPV6` as the ordinary user. Save both outputs. For each family and transport, match the receiver's label with the client's verified receipt and check the recorded source address. Each probe opens a fresh socket and allows two seconds for a response.
3. At the prompt, interrupt only the isolated test link from the independent console. For example, on a dedicated Ethernet test interface use `sudo ifconfig IFACE down`. Once delivery has failed for both families, the verifier prints a fresh challenge. At the console, inspect the affected peer routes and run the displayed challenge command as the testing user while the paths are still unavailable. Record the console type and transcript independently.
4. At the restore prompt, restore the original link and configuration through that console (for the dedicated Ethernet example, `sudo ifconfig IFACE up`). The verifier allows 90 seconds per phase. It requires fresh receipts for both families and compares interface identities, both peer paths, default paths and resolver state with the initial inventory. Stop the peer with Ctrl-C after the test. On timeout, restore the link or snapshot via the console and retain the failed observation.
5. Keep the two endpoint logs and the console transcript with the run record. Qualify only the tested Mac/build and peer network. Loopback receipts can validate the scripts but do not establish rig qualification.

## Hosted result, 2026-12-02

At revision `2861bc4`, macOS 26.7.2 (25G332) arm64, UID 501, Xray 26.11.9 executable SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`, IPv4 delivered a labelled UDP reply on en0. The IPv6 default route was absent and the probe recorded no off-tunnel IPv6 resolver receipt. The nine existing helper acceptance cases passed after the measurements. [Workflow and capture log](https://github.com/nashabanov/moth/actions/runs/46793929966)

| Operation | Measured result |
| --- | --- |
| Connect a new utun kernel control socket | Denied for UID 501; elevated helper acquired it |
| Transfer the connected FD to another ordinary process, identify its interface and close the receiver's copy | Succeeded for UID 501; sender retained its copy |
| Add/remove each IPv4 point-to-point address, including the peer /32 | Four ordinary ioctl calls returned EPERM; the elevated helper applied and released both slots |
| Change MTU from 1500 to 1400 and restore 1500 | Ordinary attempts denied; elevated changes observed in both directions |
| Add/remove the fixture IPv6 /128 alias | Ordinary attempts denied; elevated changes observed in both directions |

The initial hosted trial measured authority and connectivity. The subsequent two-job drill below qualified recovery from an isolated peer-link outage.

## Two-job CI drill

Dispatch the helper workflow from the default branch.

```sh
gh workflow run macos-utun.yml --ref main -f dual_stack=true
```

The Ubuntu controller builds a diskless Alpine Linux peer. The macOS job boots it with QEMU software emulation. The peer owns its own Linux network stack. Ordinary Mac sockets reach its UDP service through two fixture host routes via a private Ethernet pair. The guest binds its echo service to routed documentation addresses. A loopback-only frame adapter joins the far feth interface to the emulated NIC. The guest serial log records each nonce before replying. QEMU captures Ethernet frames at the guest NIC.

The Mac disables that NIC after fresh peer receipts on both paths. Each failed probe has a two-second socket deadline. The Ubuntu controller waits for the Mac's outage record, creates a fresh inspection challenge and validates the reply from the still-disconnected Mac before issuing a restore command. Only those two fixed operations are accepted. GitHub Actions artifacts carry the messages over the management network and are scoped by workflow run and attempt. The Mac repeats the peer exchanges and compares the interface, peer-route, default-route and resolver inventories after recovery and teardown.

This management channel exercises loss of the private test segment. It requires the GitHub uplink and the macOS runner process to remain available. Loss of the Mac's entire network or OS requires the physical or hypervisor console procedure above.

On 2026-12-02 both the [first completed drill](https://github.com/nashabanov/moth/actions/runs/46797051700) and the [repeat at 56f3d06](https://github.com/nashabanov/moth/actions/runs/46797538325) passed on macOS 26.7.2 (25G332), arm64. The repeat also compared the selected paths to both peer addresses before rig setup and after removal, including the initially absent IPv6 route. The separate single-route job in the same workflow passed with Xray 26.11.9, executable SHA-256 `1b2d5ebe3a4c332203db24b81a052c6d6688a7f80705090f031b7416013ee1b2`.

| Event in repeat run | Correlated observation |
| --- | --- |
| Before disconnect, ordinary UDP via feth0 | Linux and Mac recorded IPv4 label `866d2e19cae324b2372fde89200bfeb0` and IPv6 label `4eab6e0d8c280b9470af6e862374264d` |
| During outage `d21aab3eebc737755f9d4a774e053a78` | Mac answered Ubuntu's inspection challenge `6871c9f5fb353b3a0d18001eabedf68e` with interface feth0 and both probes down; Ubuntu validated the response and issued restore |
| After restore, ordinary UDP via feth0 | Linux and Mac recorded fresh IPv4 label `f11c7cc09e4e2d72882daf2d70b871ee` and IPv6 label `6f5f91020ee0df96bd143b62e42e01ec` |
| After teardown | Interface identities, both peer paths, default paths and resolver inventory matched the pre-rig snapshot |


## Installed service and user daemon

Dispatch `gh workflow run macos-utun.yml --ref BRANCH` and inspect the `ci_install.sh` step in the Mac job. The [acceptance run at 7a22dfd](https://github.com/nashabanov/moth/actions/runs/47949421325) used macOS 26.7.2 (25G332), arm64, UID 501 and Xray 26.11.9. The runner stages the CLI and helper as an ordinary package and supplies noninteractive sudo authorization. The scripts use private runtime directories and a synthetic loopback profile.

| Trigger | Independent observation |
| --- | --- |
| First and repeated setup | launchd registered one service, the protected executable matched the package, and the executable and plist had root ownership and modes 0755 and 0644. |
| Different UID or incompatible acquire message | The socket closed before descriptor delivery and the interface inventory stayed at baseline. |
| Real pinned Xray | The worker observed the same Darwin kernel control unit on the inherited FD and an additional Xray FD. The CLI reported unqualified routes and DNS and the interface inventory returned to baseline. |
| Down, engine exit, daemon exit, helper exit or active uninstall | A gated user-mode packet fixture recorded its PID after exec with the inherited FD. The observer checked process exit and restoration of the interface inventory. Surviving daemons cleared tunnel ownership. A replacement daemon accepted another pinned activation on the same runtime endpoint. |
| Substitute package image, then upgrade to its matching build | The original CLI rejected the digest. The installed bytes stayed intact. The matching new CLI selected the other protected slot and the service answered its version probe. |
| Uninstall twice | The protected directory, plist and launchd registration were absent. An ordinary tunnel command reported setup guidance without starting a daemon. |

The lifecycle fixture allows 20 seconds for independent cleanup observations and 35 seconds for an activation reply. The service bounds its initial protocol handshake to two seconds and an uncommitted lease to 30 seconds. Root-owned installation staging is recoverable on a later management command. The packet worker reaps Xray before releasing the journal generation and retries outstanding cleanup across a helper restart. Full-tunnel traffic and resolver qualification are tracked in section 3 of the proposal.


## Full-tunnel commit and independent forwarding

### Full-tunnel acceptance on macOS 26.7.2 arm64

The [seven-case Mac/Linux trial at abb9e17](https://github.com/nashabanov/moth/actions/runs/48201854148/job/147955902125) used macOS 26.7.2 (25G332), arm64 and the pinned Xray 26.11.9 binaries. The Linux guest had separate VLESS/TLS, echo, authoritative DNS and HTTPS services. The Mac used its installed helper and ordinary-user daemon. Every case started with fresh disconnected receipts, activated the public CLI and verified the detached session.

| Observation | Evidence |
| --- | --- |
| TCP and UDP over IPv4 and IPv6 | The Mac and Linux peer matched fresh labels and source addresses for each transport. Requests addressed to the outer peer followed the tunnel as well. |
| System resolver | The guest answered A and AAAA queries for a fresh name from an ordinary application. Both responses arrived at the application. Ethernet capture showed no direct DNS. |
| Unsupported protocol | A disconnected raw protocol 253 challenge appeared on Ethernet and at the Linux receiver. While connected, the next challenge appeared at the utun and was absent from both Ethernet and the receiver. |
| Stopped packet engine | While the daemon still reported connected, both UDP challenges timed out. The physical interface carried the engine transport without direct challenge packets. The daemon drained the session and both direct paths worked afterward. |
| Engine or helper termination | After each separate SIGKILL, the daemon released outstanding ownership. A repeated down succeeded, inventories matched and direct traffic worked. |
| Network transitions | The guest NIC was disabled independently while the Mac retained its physical link. A second trial changed the physical route to a new gateway and checked its persistence after release. A third removed the Ethernet carrier on the Mac and observed inactive link status. All three disconnected, restored the fixture and verified fresh direct receipts. |
| Startup cancellation and concurrent edits | The [installed-service job](https://github.com/nashabanov/moth/actions/runs/48201854148/job/147955901909) cancelled startup and replaced the active route and DNS value from a separate owner. The replacement values survived release. |

An [earlier complete run at a31c603](https://github.com/nashabanov/moth/actions/runs/48200015603) exercised the same seven transitions. At abb9e17, system verification lookups run in a cancellable child process and the Linux resolver records each query type in a single console write.

The full-tunnel fixture bounds ordinary drain observations to 45 seconds and the host carrier-loss case to eight seconds. Restoration compares interfaces, peer paths, both default routes and system DNS with the original inventory. The management channel remained available to the independent Ubuntu controller. A physical Wi-Fi access-point roam remains unverified. For that trial use an isolated Mac with two controlled access points and independent console access, switch access points while the CLI is detached, and apply the interface-loss and gateway-change checks in the [platform acceptance specification](../../../../openspec/specs/macos-platform-acceptance/spec.md).

### More-specific route replacement

On macOS 26.7.3 (25G342) arm64 with Xray 26.11.9 the [04fb247 capture](https://github.com/nashabanov/moth/actions/runs/49938452643/job/153919941305) found five direct labels out of 28 sends before the last confirmed ready sample. The [ae2e9dd rerun](https://github.com/nashabanov/moth/actions/runs/49939999560/job/153925265482) tested three fresh sessions after changes to route notification and lease teardown ordering. With 19, 23 and 26 ready samples, respectively, the captures contained zero direct labels from 22, 26 and 22 qualifying sends. All three direct positive controls appeared after revocation. Each trial restored ordinary delivery and inventory. The same run verified worker and engine exit, lost control and restored delivery after killing a fully forwarding daemon.

The `route-replacement` case in `ci_full_tunnel.py` requires the disposable dual-stack rig. While the CLI is detached, the ordinary user sends fresh UDP labels using a new socket for each send. A separate observer samples daemon readiness. The fixture inserts a more-specific physical host route to the application destination, observes the routing change, and verifies a direct positive control after readiness is revoked. Any labelled datagram on Ethernet whose send completed before a later confirmed connected status fails the test. The fixture removes its host route and repeats the baseline inventory and delivery checks. This samples the interval between status observations; kernel-enforced isolation under concurrent route changes has not been demonstrated.

### Earlier trials

The [installed-helper run at 268b318](https://github.com/nashabanov/moth/actions/runs/48191444300/job/147920018569) on macOS 26.7.2 (25G332), arm64, verified the committed utun paths to IPv4 and IPv6 destinations and the resolver's presence in `scutil --dns`. The client compared both routes, all interface indices and the resolver inventory to their pre-commit values after an ordinary release and after launchd killed the helper. The installation job also verified that the launchd successor served a version request and ran the existing lifecycle drill. Its sibling full-tunnel job stopped at synthetic profile import. No packet delivery through the full tunnel was measured in that run.

Dispatch `gh workflow run macos-utun.yml --ref BRANCH -f dual_stack=true` to run `ci_full_tunnel.py` against the Linux guest. The fixture uses Xray 26.11.9 on both machines, a resolver on the guest and an HTTPS origin signed by the disposable fixture CA. The user daemon receives that CA in its process environment. The trial compares ordinary and tunneled receipts, the Linux-observed source and the captured link headers. A fresh query under `moth.test.` identifies a particular system lookup in the resolver transcript.


The [concurrent replacement trial at db7fc4e](https://github.com/nashabanov/moth/actions/runs/48192936165/job/147925177677) replaced the active generation’s IPv4 upper-half route and its dynamic-store DNS key from a different owner. After release, independent route and store queries still showed the replacement gateway, mask and resolver. Removing those fixture-owned replacements restored the original inventory. The same run observed startup cancellation, Xray and helper termination, daemon loss and uninstall.

Use experimental IP protocol 253 for the unsupported-payload control. The Linux receiver must first observe the ordinary packet’s fresh label. During a tunnel trial, capture its successor at the utun and check both the Ethernet trace and the peer transcript. Xray 26.11.9 handles ICMP echo locally, so an echo reply cannot establish delivery to the Linux peer.

On the [routed-peer trial at 296aa29](https://github.com/nashabanov/moth/actions/runs/48194336657/job/147930042625), the disconnected Linux receiver observed the experimental IP label, then the fixture resolver received the pre-commit NS query through the pinned VLESS/TLS connection. After the helper attempted diversion, the IPv4 peer still used the physical interface. Darwin's `route add -host` exited successfully while reporting `File exists`. The control had originally installed an IPv4 host route with `-host`, and deleting a network spelled `/32` had left that host route in place. The same IPv6 experiment switched to the utun. The CLI rejected activation and the rig verified its final inventory. Reproduce with the dual-stack workflow above. The fixture now checks its less-specific routes before starting the CLI.

The [installed-helper run at ad350f9](https://github.com/nashabanov/moth/actions/runs/48196190023/job/147936501381) observed both families on the utun and compared the resolver and route inventory after release and after helper termination. The concurrent writer installed its replacement route with an explicit physical interface. The independent reader verified its gateway and prefix length, and the replacement DNS key survived release. The [companion Linux-peer job](https://github.com/nashabanov/moth/actions/runs/48196190023/job/147936501920) reproduced a rejected commit with the utun FD still held for inspection. Both peer destination routes already pointed to the utun. Static ARP and NDP entries had also installed unscoped host routes to the Ethernet next hops. The helper rejected that conflict with an existing owner. The rig now scopes its ARP entry to the test interface and uses neighbour discovery for IPv6.

With scoped ARP, the [peer run at 8c6f746](https://github.com/nashabanov/moth/actions/runs/48196728414/job/147938352926) observed the ordinary peer route on utun4, the physically scoped path via feth0, both split defaults per family and the tunnel resolver first in the unscoped inventory. The Linux resolver received a post-commit A query over the tunnel. macOS requested only A records, and the CLI rejected readiness. The [service-state trial at ea7ec74](https://github.com/nashabanov/moth/actions/runs/48197782613/job/147941987846) showed that publishing the utun IPv4 and IPv6 service dictionaries enabled AAAA on the interface-scoped resolver. The default resolver still requested only A. Its 20-second convergence check expired. Validate both families on the default resolver and require independent HTTPS receipts before treating the tunnel as ready.

The [primary-service trial at a5c626f](https://github.com/nashabanov/moth/actions/runs/48198334521/job/147943871481) reached CLI readiness after the resolver received A and AAAA queries and Moth verified HTTPS for both families. With the CLI detached, the Linux peer received eight labelled TCP/UDP exchanges covering the peer and separate application destinations on IPv4 and IPv6. Its resolver received both questions for a fresh system lookup. The next assertion could not correlate the raw protocol 253 label in the utun capture, so that run supplies no result for unsupported traffic or the later recovery cases. The [installation job on the same revision](https://github.com/nashabanov/moth/actions/runs/48198334521/job/147943871672) verified the default resolver's two query families, release, helper restart and preservation of the independently replaced route and DNS key.

## Release package acceptance

Dispatch `gh workflow run macos-utun.yml --ref BRANCH -f packages=true` to test the Homebrew formula, release archive and locked Cargo installation against the dual-stack peer. The Homebrew trial stages both shared tap formulas at the pushed candidate revision, checks cold and stale Git caches and verifies the pinned Xray dependency against `scripts/macos-xray.json`. The archive and Cargo trials use the same checksum-verified external Xray from the rig.

Each positive exchange logs its position and test nonce before sending. Match it to
`verified` and the guest's complete `received` line, including the expected source.
A timeout samples the guest log, daemon and destination route before cleanup.
The guest logs before sending its reply. A missing line at sampling time can also
mean delayed serial output. The Ethernet trace sees the outer TLS connection.

For each channel, the runner checks that the protected helper and job are absent, starts and stops an ordinary proxy, and then tests explicit tunnel setup, detached forwarding, DNS and disconnect. It upgrades a distinct compatible debug package to the release package and checks the active executable. To exercise interrupted upgrade, it reinstalls the debug package, saves the protected rollback plist and unloads the job. The release CLI must restore the previous service and finish the upgrade. The fixture compares the active protected executable with the packaged helper, probes the service and verifies removal of the job and protected files before removing the user package.

The [trial at 2e176fa](https://github.com/nashabanov/moth/actions/runs/48433118431) passed the Homebrew cycle and the archive forwarding checks. The first archive uninstall after the upgrade failed and the cleanup handler's retry succeeded. A local regression test held the service's directory lock across unload and reproduced a failed removal. The updated installer waits up to five seconds for that lock. The hosted trace did not identify which installer operation returned the original error.

In the [trial at ff70edc](https://github.com/nashabanov/moth/actions/runs/48434798330), the Homebrew cycle and archive forwarding checks passed. After the simulated interruption, the archive setup reported an uncertain outcome. The cleanup handler removed the installation and the rig restored its inventory. The package trial now inspects the active image when a protected plist remains, allows one explicit retry after that diagnostic and compares the resulting protected image before removing the user package.

The [release-candidate run at 67673a8](https://github.com/nashabanov/moth/actions/runs/48436471383/job/148776507136) passed on macOS 26.7.2 (25G332), arm64, with Xray 26.11.9. Homebrew, archive and Cargo produced 280, 265 and 327 outer TCP packets respectively in their tunnel captures. Each capture excluded direct fixture DNS, HTTPS, echo and experimental protocol 253 traffic. The guest confirmed the labelled deliveries and fresh DNS requests. Each disconnect restored its pre-session inventory and ordinary delivery. One Homebrew setup needed the explicit retry. All three channels finished upgrade, recovery and uninstall, and the final network inventory matched the pre-rig baseline.

### Separate UDP timing experiment (unverified)

Use temporary instrumentation only on a disposable two-job rig with the Linux
peer restored. Keep the first two-second result final, including any failure.

1. Record OS, runner image and CLI, helper and Xray hashes. Run 30–50 fresh
   and reinstall pairs of the short `down` trial with identical binaries and a
   new session each time. Alternate normal order and moving the TCP/UDP pair
   for `2001:db8:4078::45` to the front, balancing both orders in each phase.
   Count first failures and attempts by address, position, source port and phase.
2. Before `exchanges(True, scenario, status)`, confirm the destination utun and wait for tcpdump's
   listening signal with a deadline. Filter on `udp port 40771` and the fixture
   hosts. Match request payloads to the nonce and replies to `receipt(family, nonce)`
   on the reverse tuple. Correlate with guest records and timestamped TCP/40770
   counts in `link.pcap`. TLS hides individual requests on this link.
3. On a receive timeout observe the original socket for one extra second without
   sending. Record a matching late reply separately. Then probe once on that
   socket and once on a different local port while the first socket stays open.
   Use distinct nonces and a separate monotonic deadline for each comparison.
   Accept only its own receipt and exact guest transcript.
4. If the request is missing on utun, check the send, capture and route. If only
   the guest record is missing, inspect both Xray endpoints, transport and guest.
   With a guest record, check its reply send and return path. Stop observers in
   cleanup and retain only timings, test labels, match flags and counts before
   temporary files disappear. Check physical isolation, helper removal, ordinary
   delivery and restored inventory before continuing.
