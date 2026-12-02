"""One-route utun trial for a disposable GitHub-hosted Mac."""

import errno
import fcntl
import ipaddress
import json
import os
import re
import secrets
import select
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack, suppress
from pathlib import Path

DEST = "198.51.100.77"
LOCAL = "192.0.2.17"
REMOTE = "192.0.2.18"


def run(*args):
    return subprocess.check_output(args, text=True, timeout=8)


def route(destination, *family, missing_ok=False):
    result = subprocess.run(["/sbin/route", "-n", "get", *family, destination],
                            capture_output=True, text=True, timeout=8, env={"LC_ALL": "C"})
    if missing_ok and result.stderr.strip() == "route: writing to routing socket: not in table":
        return None
    result.check_returncode()
    fields = {}
    for line in result.stdout.splitlines():
        key, sep, value = line.strip().partition(":")
        if sep and key in ("interface", "gateway", "destination", "mask", "flags"):
            fields[key] = value.strip()
    assert "interface" in fields
    return fields


def has_explicit_host_route(fields):
    # A normal UDP send may materialize a WASCLONED entry for the default
    # gateway. It is distinct from the explicit host route owned by the trial.
    return fields.get("destination") == DEST and "WASCLONED" not in fields.get(
        "flags", ""
    )


def path_identity(fields):
    return fields.get("interface"), fields.get("gateway")


def baseline_peer(dns, interface):
    for value in re.findall(r"^\s*nameserver\[\d+\] : (\S+)", dns, re.MULTILINE):
        address = ipaddress.ip_address(value)
        if address.version == 4 and not address.is_loopback and route(value)["interface"] == interface:
            return value
    raise AssertionError("runner needs an IPv4 resolver on its ordinary network interface")


def is_baseline_receipt(packet, transaction, question):
    if len(packet) < 12:
        return False
    reply_id, flags, questions, _, _, _ = struct.unpack_from("!6H", packet)
    return (
        reply_id == transaction
        and flags & 0x8000 != 0
        and questions == 1
        and packet[12:].startswith(question)
    )


def baseline_delivery(peer, interface, stage):
    ipv6 = ipaddress.ip_address(peer).version == 6
    assert route(peer, "-inet6" if ipv6 else "-inet")["interface"] == interface
    nonce = secrets.token_hex(16).encode("ascii")
    transaction = secrets.randbits(16)
    # A unique A/IN question under the reserved .invalid domain. Even a
    # negative response carries the label received by the off-host peer.
    question = bytes([len(nonce)]) + nonce + b"\x07invalid\0\0\x01\0\x01"
    query = struct.pack("!6H", transaction, 0x0100, 1, 0, 0, 0) + question
    with socket.socket(socket.AF_INET6 if ipv6 else socket.AF_INET, socket.SOCK_DGRAM) as client:
        client.settimeout(3)
        client.connect((peer, 53))
        client.send(query)
        assert is_baseline_receipt(client.recv(4096), transaction, question), (
            f"{stage}: ordinary DNS peer receipt mismatch"
        )
    print(f"{stage}: ordinary UDP receipt {nonce.decode()} on {interface}", flush=True)


def ordinary_user_probe():
    assert os.geteuid() != 0
    with socket.socket(
        socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL
    ) as s:
        info = fcntl.ioctl(
            s, 0xC0644E03, struct.pack("=I96s", 0, b"com.apple.net.utun_control")
        )
        try:
            s.connect((struct.unpack_from("=I", info)[0], 0))
        except PermissionError as error:
            assert error.errno in (errno.EPERM, errno.EACCES)
            print("Ordinary user denied at utun connect", flush=True)
        else:
            print("Ordinary user acquired utun on this runner", flush=True)


def denied_handoff(command, request):
    before = set(socket.if_nameindex())
    client, server = socket.socketpair()
    with client, server:
        client.settimeout(3)
        client.sendall(request)
        client.shutdown(socket.SHUT_WR)
        result = subprocess.run(
            command, check=False, stdin=server, capture_output=True, timeout=5
        )
        server.close()
        assert result.returncode == 1, "expected helper rejection"
        # An unread request can cause a reset on a rejected connection.
        try:
            data, fds, _, _ = socket.recv_fds(client, 1, 1)
        except ConnectionResetError:
            data, fds = b"", []
        assert not data and not fds, "denied peer received a reply or descriptor"
    assert set(socket.if_nameindex()) == before, "interface inventory changed on denial"


def receive_tunnel(helper, cleanup):
    client, server = socket.socketpair()
    with client, server:
        client.settimeout(8)
        client.sendall(b"F")
        client.shutdown(socket.SHUT_WR)
        lifetime, helper_lifetime = socket.socketpair()
        # The shell reports its own PID, then replaces itself with the helper.
        # sudo may retain a separate monitor process, so its PID is unsuitable
        # for injecting a helper-only crash.
        with helper_lifetime:
            process = subprocess.Popen(
                [
                    "sudo",
                    "-n",
                    "/bin/sh",
                    "-c",
                    'printf "%s\\n" "$$" >&2; exec "$1" single-route-trial',
                    "moth-helper-trial",
                    helper,
                ],
                stdin=server,
                stdout=helper_lifetime,
                stderr=subprocess.PIPE,
            )
        cleanup.callback(process.stderr.close)
        cleanup.callback(lifetime.close)
        crashed = False

        def release():
            if not crashed:
                if process.poll() is None:
                    lifetime.sendall(b"D")
                assert process.wait(timeout=5) == 0, "helper release failed"

        cleanup.callback(release)
        assert select.select([process.stderr], [], [], 5)[0], "no helper PID"
        pid = int(process.stderr.readline(32))
        assert pid > 1

        server.close()
        data, fds, flags, _ = socket.recv_fds(client, 1, 1)
        assert data == b"+" and len(fds) == 1 and not flags & socket.MSG_CTRUNC
        # Darwin kernel-control sockets do not support Python's default
        # socket-family autodetection for an inherited descriptor.
        tunnel = socket.socket(
            socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL, fileno=fds[0]
        )
        lifetime.settimeout(5)
        generation = lifetime.recv(16, socket.MSG_WAITALL)
        assert len(generation) == 16

        def command(opcode):
            lifetime.sendall(opcode)
            assert lifetime.recv(1) == b"+", "helper failed to commit the operation"

        def crash(after_exit=None):
            nonlocal crashed
            assert process.poll() is None, "helper exited before interruption"
            assert (
                run("/bin/ps", "-o", "comm=", "-p", str(pid)).strip().split("/")[-1]
                == Path(helper).name
            )
            run("sudo", "-n", "/bin/kill", "-KILL", str(pid))
            status = process.wait(timeout=5)
            assert status in (-signal.SIGKILL, 128 + signal.SIGKILL), (
                f"unexpected helper status {status}"
            )
            crashed = True
            if after_exit:
                after_exit()
            run_recovery = subprocess.run(
                ["sudo", "-n", helper, "recover-single-route-trial", generation.hex()],
                stdin=tunnel,
                capture_output=True,
                timeout=5,
                check=False,
            )
            assert run_recovery.returncode == 0, "successor failed to reconcile journal"

        return crash, command, tunnel, pid


def stop(engine, sig):
    if engine.poll() is None:
        engine.send_signal(sig)
    try:
        engine.wait(timeout=3)
    except subprocess.TimeoutExpired:
        engine.kill()
        engine.wait(timeout=2)
        raise


def exchange(peer, client, port, engine):
    nonce = secrets.token_bytes(16)
    deadline = time.monotonic() + 6
    while time.monotonic() < deadline:
        assert engine.poll() is None, "Xray exited before echo"
        client.send(nonce)
        try:
            received, address = peer.recvfrom(1024)
        except TimeoutError:
            continue
        assert received == nonce and address[0] == "127.0.0.1"
        peer.sendto(received, address)
        echoed, source = client.recvfrom(1024)
        assert echoed == nonce and source == (DEST, port)
        return
    raise TimeoutError("no loopback receipt through utun")


class InterruptedAcquisition(Exception):
    """Stop acquiring resources after the selected helper crash."""


def trial(helper, xray, sig, interrupt_after=None, owner_directory=None):
    baseline = route(DEST)
    assert not has_explicit_host_route(baseline), "fixture route already exists"
    default = route("default")
    dns = run("/usr/sbin/scutil", "--dns")
    interface = default["interface"]
    assert not interface.startswith(("utun", "lo")), "expected ordinary uplink"
    peer_address = baseline_peer(dns, interface)
    case = interrupt_after or sig.name
    baseline_delivery(peer_address, interface, f"{case} before handoff")
    before_indices = socket.if_nameindex()
    before = dict(before_indices).values()
    descriptors = set(os.listdir("/dev/fd"))
    engine = None
    interrupted = False
    with suppress(InterruptedAcquisition), ExitStack() as cleanup:
        crash, command, tunnel, helper_pid = receive_tunnel(helper, cleanup)
        cleanup.enter_context(tunnel)

        def checkpoint(stage):
            nonlocal interrupted
            replace = stage == "route" and interrupt_after == "replaced-route"
            if stage != interrupt_after and not replace:
                return

            replacement = None

            def replace_route():
                nonlocal replacement
                # A separate owner changes the route while the helper is dead.
                # Destroying its disposable interface releases its own route.
                decoy = run("sudo", "-n", "/sbin/ifconfig", "feth", "create").strip()
                assert re.fullmatch(r"feth[0-9]+", decoy)
                cleanup.callback(run, "sudo", "-n", "/sbin/ifconfig", decoy, "destroy")
                run(
                    "sudo",
                    "-n",
                    "/sbin/ifconfig",
                    decoy,
                    "inet",
                    "203.0.113.81/24",
                    "up",
                )
                run(
                    "sudo",
                    "-n",
                    "/sbin/route",
                    "-n",
                    "change",
                    "-host",
                    DEST,
                    "203.0.113.82",
                    "-ifp",
                    decoy,
                    "-ifa",
                    "203.0.113.81",
                )
                replacement = route(DEST)
                assert replacement["interface"] == decoy

            crash(replace_route if replace else None)
            assert name in dict(socket.if_nameindex()).values(), (
                "missing held interface"
            )
            live = route(DEST)
            assert live["interface"] != name, (
                "successor left the fixture route installed"
            )
            if replacement:
                assert live == replacement, (
                    "successor modified the third-party replacement"
                )
            inventory = run("/sbin/ifconfig", name)
            assert "inet 192.0.2." not in inventory, "successor left fixture addresses"
            interrupted = True
            raise InterruptedAcquisition

        name = (
            tunnel.getsockopt(socket.SYSPROTO_CONTROL, 2, 32).split(b"\0")[0].decode()
        )
        assert re.fullmatch(r"utun\d+", name) and name not in before
        checkpoint("handoff")
        command(b"A")
        assert "192.0.2.19" in run("/sbin/ifconfig", name)
        checkpoint("address")
        peer = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        peer.bind(("127.0.0.1", 0))
        peer.settimeout(0.25)
        port = peer.getsockname()[1]
        directory = cleanup.enter_context(tempfile.TemporaryDirectory(dir=owner_directory))
        config = Path(directory, "config.json")
        config.write_text(
            json.dumps(
                {
                    "inbounds": [
                        {
                            "protocol": "tun",
                            "settings": {
                                "name": name,
                                "mtu": 1500,
                                "autoOutboundsInterface": "",
                            },
                        }
                    ],
                    "outbounds": [
                        {
                            "protocol": "freedom",
                            "settings": {"redirect": f"127.0.0.1:{port}"},
                        }
                    ],
                }
            )
        )
        engine = subprocess.Popen(
            [xray, "run", "-config", str(config)],
            stdin=tunnel,
            env={"XRAY_TUN_FD": "0"},
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        cleanup.callback(stop, engine, signal.SIGTERM)
        assert (
            int(run("/bin/ps", "-o", "uid=", "-p", str(engine.pid)).strip())
            == os.getuid()
        )
        checkpoint("engine")
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as control:
            control.setsockopt(socket.IPPROTO_IP, socket.IP_TTL, 1)
            control.sendto(secrets.token_bytes(16), (DEST, port))
            try:
                peer.recvfrom(1024)
            except TimeoutError:
                pass
            else:
                raise AssertionError(
                    "echo peer received traffic before installing the route"
                )
        command(b"C")
        assert route(DEST)["interface"] == name
        checkpoint("route")
        # Select the source address after the fixture route exists. Darwin
        # can retain the first source choice on a UDP socket across sends.
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
            client.settimeout(2)
            client.connect((DEST, port))
            assert client.getsockname()[0] == LOCAL, "unexpected routed source"
            try:
                exchange(peer, client, port, engine)
            except TimeoutError:
                print(
                    run(
                        "sudo",
                        "-n",
                        "/usr/bin/log",
                        "show",
                        "--last",
                        "20s",
                        "--predicate",
                        'eventMessage BEGINSWITH "utun_output" OR eventMessage BEGINSWITH "utun_framer"',
                    ),
                    flush=True,
                )
                raise
            finally:
                print(run("/usr/sbin/netstat", "-n", "-I", name, "-b"), flush=True)
        if owner_directory:
            # Expose only process and FD inventory to the observer. It receives
            # neither the generation secret nor a copy of the kernel socket.
            receipt = Path(owner_directory, "owners")
            pending = receipt.with_suffix(".pending")
            pending.write_text(json.dumps([os.getpid(), helper_pid, engine.pid, tunnel.fileno(), name]))
            pending.replace(receipt)
            time.sleep(25)
            raise AssertionError("owner interruption missed its deadline")
        checkpoint("echo")
        stop(engine, sig)
        assert sig != signal.SIGKILL or engine.returncode == -signal.SIGKILL
    deadline = time.monotonic() + 5
    while name in dict(socket.if_nameindex()).values() and time.monotonic() < deadline:
        time.sleep(0.1)
    assert name not in dict(socket.if_nameindex()).values(), "utun still present"
    assert set(socket.if_nameindex()) == set(before_indices), "interface inventory changed"
    assert set(os.listdir("/dev/fd")) == descriptors, "supervisor descriptor inventory changed"
    assert process_gone(helper_pid)
    if engine:
        assert process_gone(engine.pid)
    restored = route(DEST)
    assert not has_explicit_host_route(restored), "explicit host route still installed"
    assert path_identity(restored) == path_identity(baseline), (
        "destination path changed"
    )
    final_default = route("default")
    for key in ("gateway", "interface", "destination", "mask"):
        assert final_default.get(key) == default.get(key), (
            f"default route {key} changed"
        )
    assert run("/usr/sbin/scutil", "--dns") == dns, "resolver inventory changed"
    baseline_delivery(peer_address, interface, f"{case} after drain")
    if interrupt_after:
        assert interrupted
        print(
            f"Helper killed after {interrupt_after}: successor reconciled the held interface and restoration passed",
            flush=True,
        )
    else:
        print(f"Xray {sig.name}: UDP echo, reap and restoration passed", flush=True)


def process_gone(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        pass
    return False


def wait_for(predicate, seconds, message):
    deadline = time.monotonic() + seconds
    while not predicate():
        if time.monotonic() >= deadline:
            raise TimeoutError(message)
        time.sleep(0.05)


def lost_owners(helper, xray):
    before = set(socket.if_nameindex())
    default = route("default")
    baseline = route(DEST)
    dns = run("/usr/sbin/scutil", "--dns")
    peer = baseline_peer(dns, default["interface"])
    descriptors = set(os.listdir("/dev/fd"))
    baseline_delivery(peer, default["interface"], "owner loss before handoff")
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        label = "org.moth.trial." + secrets.token_hex(8)
        # Submit into the runner's own bootstrap namespace.
        run("/bin/launchctl", "submit", "-l", label, "-o", str(root / "output"),
            "-e", str(root / "error"), "--", sys.executable, str(Path(__file__).resolve()),
            "--session-owner", helper, xray, directory)
        try:
            receipt = root / "owners"
            wait_for(receipt.exists, 18, "session owner did not publish its routed echo")
            supervisor, privileged, engine, fd, name = json.loads(receipt.read_text())
            for pid, descriptor in [(supervisor, fd), (engine, 0)]:
                fields = run("/usr/sbin/lsof", "-a", "-p", str(pid), "-d", str(descriptor), "-Ff")
                assert f"f{descriptor}" in fields.splitlines()
            assert route(DEST)["interface"] == name
            assert Path(run("/bin/ps", "-o", "comm=", "-p", str(privileged)).strip()).name == Path(helper).name
            run("sudo", "-n", "/bin/kill", "-KILL", str(privileged))
            wait_for(lambda: process_gone(privileged), 5, "helper survived")
            recover = ["sudo", "-n", helper, "recover-orphaned-single-route-trial"]
            refused = subprocess.run(recover, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
            assert refused.returncode == 1 and route(DEST)["interface"] == name
            os.kill(supervisor, signal.SIGKILL)
            # launchd owns the job's process group and collects the packet
            # process after loss of the main process. The observer never signals Xray.
            wait_for(lambda: all(process_gone(pid) for pid in (supervisor, engine)), 8,
                     "session owner or orphaned Xray still present")
            wait_for(lambda: set(socket.if_nameindex()) == before, 5, "utun did not disappear")
            restored = route(DEST)
            assert not has_explicit_host_route(restored)
            assert path_identity(restored) == path_identity(baseline)
            for _ in range(2):
                subprocess.run(recover, stdin=subprocess.DEVNULL, check=True, timeout=5)
        finally:
            if (root / "error").exists():
                print((root / "error").read_text()[-2400:], flush=True)
            # A one-shot submitted job can already be unregistered after exit.
            status = subprocess.run(["/bin/launchctl", "list", label], capture_output=True, timeout=5)
            if status.returncode == 0:
                run("/bin/launchctl", "remove", label)
    assert path_identity(route("default")) == path_identity(default)
    assert run("/usr/sbin/scutil", "--dns") == dns
    assert set(os.listdir("/dev/fd")) == descriptors
    baseline_delivery(peer, default["interface"], "owner loss after drain")
    print("Both owners and Xray gone; orphan journal reconciled twice", flush=True)


if __name__ == "__main__":
    if sys.argv[1] == "--session-owner":
        trial(sys.argv[2], sys.argv[3], signal.SIGTERM, owner_directory=sys.argv[4])
        sys.exit(1)

    if sys.argv[1] == "--root-peer":
        # sudo supplies the enrolling runner UID. The kernel reports root as
        # the creator of this socket pair, even though its request is valid.
        assert os.geteuid() == 0 and int(os.environ["SUDO_UID"]) != 0
        denied_handoff([sys.argv[2], "single-route-trial"], b"F")
        sys.exit(0)

    ordinary_user_probe()
    helper = sys.argv[1]
    run("sudo", "-n", sys.executable, "-I", __file__, "--root-peer", helper)
    denied_handoff(["sudo", "-n", helper, "single-route-trial"], b"R")
    print("Different UID and out-of-scope operation denied", flush=True)
    lost_owners(*sys.argv[1:])
    for termination in (signal.SIGTERM, signal.SIGKILL):
        trial(*sys.argv[1:], termination)
    for stage in ("handoff", "address", "engine", "route", "echo", "replaced-route"):
        trial(*sys.argv[1:], signal.SIGTERM, interrupt_after=stage)
