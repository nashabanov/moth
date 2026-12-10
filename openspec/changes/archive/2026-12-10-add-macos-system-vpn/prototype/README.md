# Darwin descriptor handoff fixture

The prototype isolates one part of task 1.2. A privileged network agent and an ordinary-user packet process follow the role split used by [OpenVPN 3 on macOS](https://github.com/OpenVPN/openvpn3/blob/master/client/ovpncli.cpp). The fixture uses a Moth-specific protocol. Its caller supplies a connected Unix stream, the enrolled UID and an acquisition callback. The client sends the single byte `F` and half-closes its stream. The agent checks the kernel peer identity and complete request before acquiring the interface and sends one descriptor with a one-byte acknowledgement.

The caller must serialize admission, close each peer after the exchange, and track the original descriptor through teardown. This primitive does not enforce generation ownership or revoke a descriptor already received by the client.

Run the standalone Darwin test as an ordinary user. It substitutes a pipe for the tunnel. After receipt it spawns a sibling witness with close-by-default inheritance, then maps the received descriptor to FD 3 only for a synthetic packet process. Each child checks its effective UID and descriptor visibility after exec. The packet process reads the fixture byte. The parent checks retention of the sender's descriptor, denial for a mismatched enrollment, and rejection of empty, unknown and extended requests. These checks exercise the fixture launcher. Production launcher integration is task 0.4.

```sh
cargo test --locked -p moth-tunnel-helper
```

The [recorded macOS CI trial](https://github.com/nashabanov/moth/actions/runs/46783587126) exercised the original C executable with real utun handoff, ordinary-user Xray, a controlled IPv4 host route and cleanup after engine exit. Re-run the manual workflow to qualify changes to the helper. Separate client identities, helper loss and interrupted acquisition remain acceptance scenarios.

Run the CLI parser contract from the repository root on macOS with `cargo test --locked -p moth --bin moth tunnel_cli_tests`. Parsing these argument vectors does not dispatch commands or install a helper.

## First run

On macOS 27.0.1 (26A434), arm64, UID 501, at revision `88bb100`, the positive parser contract first failed on `moth tunnel setup`; the argument rejection test passed. The Darwin fixture compiled with the flags above and exited 0. Its assertions observed the pipe byte across exec, closure in the sibling, retention in the sender, and rejection of the mismatched enrollment and malformed requests. This run used socketpair and a pipe and made no system network changes.

## User-mode adapter and ownership tests

The production packet spawn path uses the child's standard input descriptor for the connected socket and sets `XRAY_TUN_FD=0` for that launch. The synthetic packet process reads its descriptor number from the environment. The pinned engine takes its configuration from a file. Real-engine operation on a utun remains unverified.

Reproduce with `cargo test --locked -p moth-xray packet_launch_tests` and `cargo test --locked -p moth-core tunnel::tests`. On the same Mac, the synthetic child wrote its receipt through the mapped descriptor. Eight cancellation cycles each reaped the packet process and observed EOF while the unrelated child was alive. The isolated test process compared its open descriptor count to baseline after each drain and failed exec. Allow up to two seconds to observe EOF. The pure state tests rejected a competing connection and a stale commit and retained unreleased assets after a failed DNS check.

## Installed engine on an isolated packet stream

On 2026-12-02, macOS 27.0.1 (26A434), arm64, UID 501, Homebrew Xray 26.11.9 (Mach-O SHA-256 `d078e3636899f76db97064d07fdc0f3f27450ed72bc3ccd44974e7d61989d4d4`) received one end of a Unix datagram socket pair as FD 0. Run `python3 openspec/changes/archive/2026-12-10-add-macos-system-vpn/prototype/isolated_datapath.py` from the repository root. The fixture injects a Darwin-framed IPv4/UDP payload with a fresh nonce and redirects Xray's outbound to an ephemeral IPv4 loopback echo socket. The peer observed the nonce and the injector observed a reply with reversed addresses, reversed ports and the original nonce in both runs. The harness terminated and reaped Xray (exit 0 and signal 15 respectively) and closed its sockets. No system interface, route or DNS setting was acquired. The experiment exercises inherited FD mode and a real engine packet round trip. Kernel utun handoff, system routing, crash restoration, DNS, IPv6 and TCP remain unqualified.
## Ordinary-user kernel control probe

On macOS 27.0.1 (26A434), arm64, UID 501, outside the application sandbox, opening an AF_SYSTEM datagram socket and looking up the utun control ID succeeded. Connecting with unit zero (kernel-selected interface) failed with EPERM. The interface names from if_nameindex matched before and after the closed socket. No Xray process was started in this trial. Reproduce the acquisition probe as an ordinary user:

```python
import fcntl
import socket
import struct

with socket.socket(socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL) as control:
    request = struct.pack("=I96s", 0, b"com.apple.net.utun_control")
    info = fcntl.ioctl(control, 0xc0644e03, request)  # Darwin CTLIOCGINFO
    control.connect((struct.unpack_from("=I", info)[0], 0))
```

## Helper interruption trial

The manual workflow builds the workspace helper and uses a fresh runner for the job. The trial requests an FD from a different kernel UID and sends an out-of-scope opcode from the enrolled UID. Each denial requires an empty descriptor reply and the baseline interface inventory.

For each of handoff, address setup, engine spawn, host route commit and confirmed echo, the supervisor kills the identified helper process. The sudo monitor reports its exit. The supervisor drains its own acquisitions and compares the fixture route, default path, resolver state and interface inventory with the baseline. This measures supervised cleanup. Recovery when both privileged and ordinary-user owners disappear requires a separate restart trial. On 2026-12-02, the [hosted trial](https://github.com/nashabanov/moth/actions/runs/46785080173) passed all five helper interruption cases, both admission denials and both engine termination cases at commit `280cb7b` on macOS 26.7.2 (25G332), arm64, Xray 26.11.9. The supervisor remained alive in all cases. Reproduce by dispatching `macos-utun.yml` at the tested revision on a branch.

## Successor-owned route recovery

On macOS 26.7.2 (25G332), arm64, Xray 26.11.9, the [hosted trial at b431022](https://github.com/nashabanov/moth/actions/runs/46787299282) exercised the helper-owned point-to-point addresses. The commit operation adds the address whose peer is the fixture destination, creating a kernel-managed IPv4 host route. The helper records its generation, pinned interface index and acquisition intent in its root-only journal before each address operation. A successor validates the generation and retained utun descriptor and compares the live address and route state with the journal. Removing the matching address lets Darwin check the route's interface-address owner during deletion.

Dispatch `macos-utun.yml` on this branch to reproduce. The runner killed the helper after descriptor handoff, address setup, engine start, route commit and successful echo. Within the five-second recovery invocation deadline a fresh helper reconciled the recorded intent. Independent address and route lookups took place while the observer still held the interface open. In a sixth case another network owner changed the live host route to a disposable feth interface after the kill. The observer verified its route fields across recovery, then destroyed the decoy independently. Final observations confirmed disappearance of the fixture interface, restoration of the destination and default paths and baseline resolver state. Python issued no route deletion. The positive controls also passed for normal and forced Xray termination.

The recovery command currently requires the surviving supervisor to supply the generation and live kernel control descriptor. A machine reboot, loss of both processes, and recovery of a deployed launchd service remain outside the measured result.

## Ordinary delivery after drain

On 2026-12-02 at commit `9dc9055`, the disposable macOS 26.7.2 (25G332) arm64 runner with Xray 26.11.9 received 16 distinct labelled replies over its ordinary IPv4 interface, en0. Each of the two engine termination cases and six helper interruption cases produced one receipt before handoff and one after the interface, route and resolver restoration checks. The supervisor stayed alive during recovery. [Hosted run and receipt log](https://github.com/nashabanov/moth/actions/runs/46790017846)

Dispatch `macos-utun.yml` on the tested branch to reproduce. The runner needs an IPv4 nameserver reachable over the default route's interface. Each measurement opens a fresh connected UDP socket to the same configured resolver and sends a DNS question with a random 128-bit label under .invalid. The client allows three seconds for a response containing the matching transaction ID and question. This measures a round trip to a network peer using ordinary application sockets. System resolver API behavior, tunnel DNS and IPv6 require separate trials.

## Loss of both owners after confirmed packet delivery

On 2026-12-02 at `9595ad7`, macOS 26.7.2 (25G332) arm64, Xray 26.11.9, the single-route workflow passed nine cases. Reproduce by dispatching `macos-utun.yml` at that revision. The additional case uses a transient ordinary-user launchd job in the runner's bootstrap namespace. The observer remains outside the job and receives only PIDs, a descriptor number and the interface name. [Hosted run](https://github.com/nashabanov/moth/actions/runs/46790700507)

After a labelled echo through the committed route, the observer checked the supervisor's descriptor and Xray's FD 0 with lsof, verified the route and killed the privileged helper. While the supervisor and Xray still held the interface, a fresh helper invoked without a descriptor or generation rejected orphan recovery. The observer killed the supervisor. Within the eight-second process deadline, the supervisor and Xray both disappeared under launchd process-group management. The observer sent no signal to Xray.

Before invoking orphan recovery again, the observer verified that Darwin had released the utun and restored the destination path. The successor locked the protected journal and checked both the live interface inventory and the host route before retiring the intent. A second invocation succeeded, and the next trial acquired a new generation. The observer checked its descriptor inventory, default path, resolver state and a fresh ordinary IPv4/UDP receipt on en0 after drain. The other eight cases also compared process exit, the supervisor's open descriptor numbers and the interface inventory after teardown.

The evidence applies to one controlled IPv4 host route with ordinary-user Xray in the transient job. Production launchd installation, automatic invocation of the successor, reboot, dual-stack routing and tunnel DNS remain unverified. A live or reused interface index leaves the orphan record outstanding for retry.
