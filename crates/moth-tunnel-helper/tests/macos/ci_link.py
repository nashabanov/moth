"""Two-job isolated Ethernet drill. Its management messages are fixed operations."""
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import sys
import time

from ci_single_route import route, run
from rig import exchange, ipv6_default, unreachable

V4 = "198.51.100.45"
V6 = "2001:db8:4077::45"
ENDPOINTS = [(socket.AF_INET, V4), (socket.AF_INET6, V6)]


def check_command(message, operation, outage):
    if message.get("op") != operation or message.get("outage") != outage:
        raise ValueError("unexpected operation or stale outage")


def save(name, value):
    Path(name + ".json").write_text(json.dumps(value))


def read(name):
    return json.loads(Path(name + ".json").read_text())


def download(name):
    attempt = os.environ["GITHUB_RUN_ATTEMPT"]
    deadline = time.monotonic() + 600
    while time.monotonic() < deadline:
        result = subprocess.run(["gh", "run", "download", os.environ["GITHUB_RUN_ID"],
                                 "-R", os.environ["GITHUB_REPOSITORY"], "-n", f"{name}-{attempt}",
                                 "-D", "."], capture_output=True, timeout=90)
        if result.returncode == 0:
            return
        other = "dual-stack / mac" if name in ("outage", "inspection") else "dual-stack / controller"
        jobs = json.loads(run("gh", "run", "view", os.environ["GITHUB_RUN_ID"],
                              "-R", os.environ["GITHUB_REPOSITORY"], "--json", "jobs"))["jobs"]
        if any(job["name"] == other and job["conclusion"] in ("failure", "cancelled", "timed_out")
               for job in jobs):
            raise RuntimeError(f"{other} ended before publishing {name}")
        time.sleep(5)
    raise TimeoutError(f"missing run artifact {name}")


def peer_path(family, address):
    path = route(address, "-inet6" if family == socket.AF_INET6 else "-inet", missing_ok=True)
    if path is None:
        return None
    return [path["interface"], path.get("gateway")]


def snapshot():
    return {
        "peer_paths": [peer_path(*endpoint) for endpoint in ENDPOINTS],
        "interfaces": sorted(socket.if_nameindex()),
        "default": route("default"),
        "ipv6_default": ipv6_default(),
        "dns": hashlib.sha256(run("/usr/sbin/scutil", "--dns").encode()).hexdigest(),
    }


def same_snapshot(name):
    if json.loads(json.dumps(snapshot())) != read(name):
        raise ValueError(f"{name} inventory was not restored")


def qmp(command, **arguments):
    with socket.socket(socket.AF_UNIX) as channel:
        channel.settimeout(4)
        channel.connect("qmp.sock")
        with channel.makefile("rwb", buffering=0) as stream:
            assert "QMP" in json.loads(stream.readline())
            for op, args in [("qmp_capabilities", {}), (command, arguments)]:
                stream.write(json.dumps({"execute": op, "arguments": args}).encode() + b"\n")
                while True:
                    message = json.loads(stream.readline())
                    if "event" not in message:
                        if "return" not in message:
                            raise ValueError(message)
                        break


def test_interface():
    name = route("192.168.247.2")["interface"]
    if not re.fullmatch(r"feth\d+", name) or name in dict(read("initial")["interfaces"]).values():
        raise ValueError("expected the newly created test Ethernet endpoint")
    return name


def capture_delivery(stage):
    paths = []
    for family, address in ENDPOINTS:
        path = route(address, "-inet6" if family == socket.AF_INET6 else "-inet")
        assert path["interface"] == test_interface()
        paths.append(path["interface"])
        for kind, protocol in [(socket.SOCK_DGRAM, "UDP"), (socket.SOCK_STREAM, "TCP")]:
            nonce = exchange(family, address, kind)
            source = "192.168.247.1" if family == socket.AF_INET else "fd77:6d6f:7468:11::1"
            line = f"received {protocol} {family.name} {nonce} {source}"
            deadline = time.monotonic() + 2
            while line not in Path("peer.log").read_text(errors="replace").splitlines():
                if time.monotonic() >= deadline:
                    raise ValueError("missing Linux peer receipt from the isolated Mac interface")
                time.sleep(0.05)
    print(stage, paths, flush=True)


def both_down():
    if not all(unreachable(*endpoint, kind) for endpoint in ENDPOINTS
               for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM)):
        raise ValueError("both test paths must be down")


def perform(action):
    if action == "initial":
        save("initial", snapshot())
    elif action == "interrupt":
        name = test_interface()
        run("sudo", "-n", "/sbin/ifconfig", name, "inet6", "fd77:6d6f:7468:11::1", "prefixlen", "64", "alias")
        # Pin the Ethernet neighbour to this synthetic link. An unscoped
        # permanent ARP/NDP entry also installs a system-wide IP host route.
        # IPv6 discovers the guest on-link through ordinary NDP.
        run("sudo", "-n", "/usr/sbin/arp", "-s", "192.168.247.2", "52:54:00:12:34:56",
            "ifscope", name)
        run("sudo", "-n", "/sbin/route", "-n", "add", "-host", V4, "192.168.247.2")
        run("sudo", "-n", "/sbin/route", "-n", "add", "-inet6", V6 + "/128", "fd77:6d6f:7468:11::2")
        print("peer routes", route(V4), route(V6, "-inet6"), flush=True)
        deadline = time.monotonic() + 75
        while not all(not unreachable(*endpoint) for endpoint in ENDPOINTS):
            if time.monotonic() >= deadline:
                raise TimeoutError("guest did not answer on both families")
            time.sleep(1)
        capture_delivery("before interruption")
        save("baseline", snapshot())
        qmp("set_link", name="peer", up=False)
        both_down()
        save("outage", {"outage": secrets.token_hex(16)})
    elif action == "issue-inspect":
        save("inspect", dict(read("outage"), op="inspect", challenge=secrets.token_hex(16)))
    elif action == "inspect":
        message = read("inspect")
        check_command(message, action, read("outage")["outage"])
        both_down()
        save("inspection", dict(message, interface=test_interface(), observations=["IPv4 down", "IPv6 down"]))
    elif action == "issue-restore":
        report = read("inspection")
        for key, value in read("inspect").items():
            assert report[key] == value
        assert report["observations"] == ["IPv4 down", "IPv6 down"]
        save("restore", dict(read("inspect"), op="restore"))
        print("Controller received inspection during outage; issuing restore", flush=True)
    elif action == "restore":
        message = read("restore")
        check_command(message, action, read("outage")["outage"])
        assert message["challenge"] == read("inspection")["challenge"]
        both_down()
        qmp("set_link", name="peer", up=True)
        capture_delivery("after controller restore")
        same_snapshot("baseline")
    elif action == "clean":
        deadline = time.monotonic() + 15
        while json.loads(json.dumps(snapshot())) != read("initial") and time.monotonic() < deadline:
            time.sleep(0.5)
        same_snapshot("initial")
    else:
        raise ValueError("unknown rig action")


if __name__ == "__main__":
    if sys.argv[1] == "download":
        download(sys.argv[2])
    else:
        perform(sys.argv[1])
