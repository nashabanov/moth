"""Measure the installed helper's network commit on a disposable Actions Mac."""
import array
import ipaddress
import os
import socket
import subprocess
import time

from ci_single_route import route, run

CONTROL = "/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock"
DNS = ipaddress.IPv6Address("2001:db8:4077::53")
V4 = "198.51.100.91"
V6 = "2001:db8:4077::91"


def snapshot():
    return (set(socket.if_nameindex()), route(V4), route(V6, "-inet6", missing_ok=True),
            run("/usr/sbin/scutil", "--dns"))


def wait(check, message):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if check():
            return
        time.sleep(0.1)
    raise RuntimeError(message)


def scutil(script):
    result = subprocess.run(["sudo", "-n", "/usr/sbin/scutil"], input=script, text=True,
                            capture_output=True, timeout=4, check=True)
    return result.stdout


def trial(kill=False, replace=False, dns=DNS, peer=V4):
    before = snapshot()
    underlay = route("default")
    with socket.socket(socket.AF_UNIX) as channel:
        channel.settimeout(8)
        channel.connect(CONTROL)
        channel.sendall(b"FMTH1")
        tag, ancillary, _, _ = channel.recvmsg(1, socket.CMSG_SPACE(4))
        assert tag == b"+" and len(ancillary) == 1
        level, kind, value = ancillary[0]
        assert (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS)
        fds = array.array("i")
        fds.frombytes(value)
        assert len(fds) == 1
        with socket.socket(socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL, fileno=fds[0]) as interface:
            name = interface.getsockopt(2, 2, 32).rstrip(b"\0").decode()
            assert name.startswith("utun")
            with channel.makefile("rb", buffering=0) as frames:
                generation = channel.recv(16, socket.MSG_WAITALL)
                assert len(generation) == 16
                channel.sendall(b"C" + generation + b"\x06" + dns.packed + b"\x04" + ipaddress.IPv4Address(peer).packed)
                acknowledgement = frames.read(1)
                if acknowledgement != b"+":
                    # Only the disposable lab runs this script. Keep the kernel
                    # inventory while this process still owns its duplicate FD.
                    print("rejected commit inventory", run("/usr/sbin/netstat", "-rn"), flush=True)
                    raise AssertionError("helper rejected route/DNS commit")
                assert route(V4)["interface"] == name
                assert route(V6, "-inet6")["interface"] == name
                def dual_stack_resolver():
                    inventory = run("/usr/sbin/scutil", "--dns")
                    first = inventory.partition("resolver #1\n")[2].partition("resolver #2\n")[0]
                    return all(item in first for item in (str(dns), "Request A records", "Request AAAA records"))
                try:
                    wait(dual_stack_resolver, "system resolver did not enable A and AAAA on the tunnel")
                except RuntimeError:
                    service = f"State:/Network/Service/org.moth.tunnel.{generation.hex()}"
                    for entity in ("IPv4", "IPv6", "DNS"):
                        print(entity, scutil(f"show {service}/{entity}\n"), flush=True)
                    print(run("/usr/sbin/scutil", "--dns"), run("/usr/sbin/scutil", "--nwi"), flush=True)
                    raise
                print(f"observed IPv4, IPv6 and session DNS on {name}", flush=True)
                if replace:
                    key = f"State:/Network/Service/org.moth.tunnel.{generation.hex()}/DNS"
                    scutil("d.init\nd.add ServerAddresses * 192.0.2.53\n"
                           "d.add SupplementalMatchDomains * replaced.test\n" + f"set {key}\n")
                    assert "192.0.2.53" in scutil(f"show {key}\n")
                    gateway = underlay["gateway"]
                    run("sudo", "-n", "/sbin/route", "-n", "delete", "-inet", "-net", "128.0.0.0/1", "-interface", name)
                    run("sudo", "-n", "/sbin/route", "-n", "add", "-inet", "-net", "128.0.0.0/1", gateway, "-ifp", underlay["interface"])
                    installed = route(V4)
                    assert installed.get("gateway") == gateway and installed.get("mask") == "128.0.0.0", installed
                    assert installed["interface"] == underlay["interface"], installed
                if kill:
                    subprocess.run(["sudo", "-n", "/bin/launchctl", "kill", "SIGKILL",
                                    "system/org.moth.tunnel"], check=True, timeout=5)
                    assert frames.read(1) == b""
        if not kill:
            try:
                channel.sendall(b"D" + generation)
                ack = channel.recv(1)
            except (BrokenPipeError, ConnectionResetError):
                ack = b""
            if replace and not ack:
                # The route notification can revoke this lease before the
                # explicit down. Confirm the same generation via a fresh peer.
                def reconciled():
                    with socket.socket(socket.AF_UNIX) as retry:
                        retry.settimeout(2)
                        try:
                            retry.connect(CONTROL)
                            retry.sendall(b"R" + generation)
                            return retry.recv(1) == b"+"
                        except OSError:
                            return False
                wait(reconciled, "replacement interrupted cleanup")
            else:
                assert ack == b"+"
    if replace:
        try:
            assert "192.0.2.53" in scutil(f"show {key}\n"), "successor resolver was removed"
            kept = route(V4)
            assert kept.get("gateway") == gateway and kept.get("mask") == "128.0.0.0", kept
            print("replacement /1 route and replacement DNS key survived release", flush=True)
        finally:
            scutil(f"remove {key}\n")
            run("sudo", "-n", "/sbin/route", "-n", "delete", "-inet", "-net", "128.0.0.0/1", gateway)
    wait(lambda: snapshot() == before, "pre-commit interface, routes or DNS were not restored")
    if kill:
        def successor_live():
            with socket.socket(socket.AF_UNIX) as probe:
                probe.settimeout(1)
                try:
                    probe.connect(CONTROL)
                    probe.sendall(b"V")
                    return probe.recv(4, socket.MSG_WAITALL) == b"MTH1"
                except OSError:
                    return False
        wait(successor_live, "launchd successor did not serve a version request")
    print("restoration confirmed after " + ("helper kill" if kill else "release"), flush=True)


if __name__ == "__main__":
    assert os.environ.get("GITHUB_ACTIONS") == "true" and os.geteuid() != 0
    trial(False)
    trial(True)
    trial(replace=True)
