# Qualify a recoverable macOS rig

Task 1.1 uses an ordinary-user process on a disposable Mac, a second machine on an isolated dual-stack segment, and a console outside the tested network. Supply a serial, hypervisor or local physical console where the operator can inspect and restore the Mac if both peer routes fail. Keep the runner's management interface separate from the test link.

## Hosted measurements

Dispatch `gh workflow run macos-utun.yml --ref BRANCH`. The workflow records sw_vers, architecture, UID, Xray version and executable SHA-256. The hosted inventory probes ordinary DNS delivery and reports the IPv6 default and any configured off-tunnel IPv6 resolver receipt. An exit status of zero for this inventory means the measurements ran. Full qualification requires the console exercise below.

The authority trial builds the helper's Darwin address adapter as a temporary library and calls the same ioctls under the runner UID on a real, held utun. It compares creation and deletion of the fixture addresses (including the kernel-created /32) with the helper's elevated operations, observes live addresses and route state, and checks restoration after all FD copies close. It also measures MTU changes and IPv6 alias add/remove on the fixture utun. The subprocess receiving an FD over SCM_RIGHTS runs as the ordinary user. Process invocations have bounded deadlines; the worker checks final interface, route and resolver inventories.

## Independent console and controlled delivery

1. Save a snapshot or identify a tested console restore procedure. Record Mac model/architecture, OS build, checkout revision, `xray version`, `shasum -a 256 PATH_TO_XRAY`, and the ordinary UID. Assign the peer one reachable IPv4 address and one reachable IPv6 address on the isolated link. Allow UDP port 40771 from the Mac. Both commands below run from the repository root.
2. On the peer, run `python3 -B crates/moth-tunnel-helper/tests/macos/rig.py peer PEER_IPV4 PEER_IPV6`. On the Mac, run `python3 -B crates/moth-tunnel-helper/tests/macos/rig.py qualify PEER_IPV4 PEER_IPV6` as the ordinary user. Save both outputs. For each family, match the receiver's label with the client's verified receipt. Each probe opens a fresh socket and allows two seconds for a response.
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

Dispatch `gh workflow run macos-utun.yml --ref BRANCH` and inspect the `installation` job. The [acceptance run at 7a22dfd](https://github.com/nashabanov/moth/actions/runs/47949421325) used macOS 26.7.2 (25G332), arm64, UID 501 and Xray 26.11.9. The runner stages the CLI and helper as an ordinary package and supplies noninteractive sudo authorization. The scripts use private runtime directories and a synthetic loopback profile.

| Trigger | Independent observation |
| --- | --- |
| First and repeated setup | launchd registered one service, the protected executable matched the package, and the executable and plist had root ownership and modes 0755 and 0644. |
| Different UID or incompatible acquire message | The socket closed before descriptor delivery and the interface inventory stayed at baseline. |
| Real pinned Xray | The worker observed the same Darwin kernel control unit on the inherited FD and an additional Xray FD. The CLI reported unqualified routes and DNS and the interface inventory returned to baseline. |
| Down, engine exit, daemon exit, helper exit or active uninstall | A gated user-mode packet fixture recorded its PID after exec with the inherited FD. The observer checked process exit and restoration of the interface inventory. Surviving daemons cleared tunnel ownership. A replacement daemon accepted another pinned activation on the same runtime endpoint. |
| Substitute package image, then upgrade to its matching build | The original CLI rejected the digest. The installed bytes stayed intact. The matching new CLI selected the other protected slot and the service answered its version probe. |
| Uninstall twice | The protected directory, plist and launchd registration were absent. An ordinary tunnel command reported setup guidance without starting a daemon. |

The lifecycle fixture allows 20 seconds for independent cleanup observations and 35 seconds for an activation reply. The service bounds its initial protocol handshake to two seconds and an uncommitted lease to 30 seconds. Root-owned installation staging is recoverable on a later management command. The packet worker reaps Xray before releasing the journal generation and retries outstanding cleanup across a helper restart. Full-tunnel traffic and resolver qualification are tracked in section 3 of the proposal.
