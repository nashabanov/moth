"""Measure the single-route helper's Darwin calls on a disposable Mac."""
import ctypes
import errno
import os
import re
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
from contextlib import ExitStack

from ci_single_route import DEST, path_identity, receive_tunnel, route, run, wait_for


def measure_link_settings(name):
    def measure(applied, *args):
        assert not applied()
        operation = ["/sbin/ifconfig", name, *args]
        attempt = subprocess.run(operation, capture_output=True, text=True, timeout=5,
                                env={"LC_ALL": "C"})
        if applied():
            print(f"{' '.join(args)}: ordinary UID changed live state")
            return
        # Darwin ifconfig can print the ioctl failure and exit zero.
        assert "permi" in attempt.stderr.lower(), attempt.stderr
        run("sudo", "-n", *operation)
        assert applied()
        print(f"{' '.join(args)}: ordinary UID denied, elevated operation succeeded")

    def mtu():
        return int(re.search(r"\bmtu (\d+)", run("/sbin/ifconfig", name))[1])

    original = mtu()
    changed = 1400 if original != 1400 else 1450
    measure(lambda: mtu() == changed, "mtu", str(changed))
    assert mtu() == changed
    measure(lambda: mtu() == original, "mtu", str(original))
    assert mtu() == original
    address = "fd77:6d6f:7468::17"
    assert address not in run("/sbin/ifconfig", name)
    measure(lambda: address in run("/sbin/ifconfig", name), "inet6", address, "prefixlen", "128", "alias")
    assert address in run("/sbin/ifconfig", name)
    measure(lambda: address not in run("/sbin/ifconfig", name), "inet6", address, "-alias")
    assert address not in run("/sbin/ifconfig", name)


def main(helper):
    assert os.geteuid() != 0
    before = set(socket.if_nameindex())
    default = route("default")
    destination = path_identity(route(DEST))
    dns = run("/usr/sbin/scutil", "--dns")
    with tempfile.TemporaryDirectory() as directory, ExitStack() as observer, ExitStack() as cleanup:
        source = Path(__file__).resolve().parents[2] / "src/macos"
        library = Path(directory, "effects.dylib")
        run("cc", "-dynamiclib", str(source / "handoff.c"), str(source / "open_utun.c"),
            "-o", str(library))
        effects = ctypes.CDLL(str(library), use_errno=True)
        _, command, tunnel, _ = receive_tunnel(helper, cleanup)
        observer.enter_context(tunnel)
        index = effects.moth_trial_index(tunnel.fileno())
        name = socket.if_indextoname(index)
        assert name.startswith("utun") and (index, name) not in before

        # Transfer a real utun FD between ordinary processes and close the receiver's copy.
        sender, receiver = socket.socketpair()
        with sender, receiver:
            socket.send_fds(sender, [b"F"], [tunnel.fileno()])
            subprocess.run([sys.executable, __file__, "--receive", name], stdin=receiver,
                           check=True, timeout=5)
        assert effects.moth_trial_index(tunnel.fileno()) == index
        print("SCM_RIGHTS send, receive, identify and close: ordinary UID", os.getuid())

        def denied(slot, operation):
            assert effects.moth_trial_address(index, slot, operation) == -1
            error = ctypes.get_errno()
            assert error in (errno.EPERM, errno.EACCES), os.strerror(error)
            print(f"slot={slot} operation={operation} uid={os.getuid()} errno={error}")

        measure_link_settings(name)

        for slot, opcode in enumerate((b"A", b"C")):
            assert effects.moth_trial_address(index, slot, 0) == 0
            denied(slot, 1)
            command(opcode)
            assert effects.moth_trial_address(index, slot, 0) == 1
            denied(slot, 2)
            assert effects.moth_trial_address(index, slot, 0) == 1
        assert route(DEST)["interface"] == name
        # Release through the root helper while retaining the ordinary process's FD.
        cleanup.close()
        assert all(effects.moth_trial_address(index, slot, 0) == 0 for slot in (0, 1))
        assert route(DEST)["interface"] != name
    wait_for(lambda: set(socket.if_nameindex()) == before, 5, "interface inventory changed")
    assert path_identity(route(DEST)) == destination and route("default") == default
    assert run("/usr/sbin/scutil", "--dns") == dns
    print("Privileged address/peer route acquisition and release verified.")


if __name__ == "__main__":
    if sys.argv[1] == "--receive":
        with socket.socket(fileno=0) as channel:
            data, fds, flags, _ = socket.recv_fds(channel, 1, 1)
            assert data == b"F" and len(fds) == 1 and not flags & socket.MSG_CTRUNC
            with socket.socket(socket.AF_SYSTEM, socket.SOCK_DGRAM,
                               socket.SYSPROTO_CONTROL, fileno=fds[0]) as tunnel:
                assert tunnel.getsockopt(socket.SYSPROTO_CONTROL, 2, 32).rstrip(b"\0").decode() == sys.argv[2]
    else:
        main(sys.argv[1])
