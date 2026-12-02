"""IPv4/IPv6 controlled peer and macOS disposable rig qualification."""
import argparse
import hashlib
import ipaddress
import os
import re
from pathlib import Path
import secrets
import select
import socket
import subprocess
import tempfile
import time
from contextlib import ExitStack

from ci_single_route import baseline_delivery, baseline_peer, route, run

PORT = 40771


def receipt(family, nonce):
    prefix = b"MOTH4" if family == socket.AF_INET else b"MOTH6"
    return prefix + hashlib.sha256(prefix + nonce).digest()[:11]


def verify_delivery(family, nonce, reply):
    return reply == receipt(family, nonce)


def peer(endpoints):
    with ExitStack() as stack:
        listeners = []
        for family, address in endpoints:
            listener = stack.enter_context(socket.socket(family, socket.SOCK_DGRAM))
            if family == socket.AF_INET6:
                listener.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
            listener.bind((address, PORT))
            listeners.append(listener)
        print("peer ready on both families", flush=True)
        while True:
            for listener in select.select(listeners, [], [])[0]:
                nonce, source = listener.recvfrom(1024)
                if len(nonce) == 16:
                    print(f"received {listener.family.name} {nonce.hex()}", flush=True)
                    listener.sendto(receipt(listener.family, nonce), source)


def exchange(family, address):
    nonce = secrets.token_bytes(16)
    with socket.socket(family, socket.SOCK_DGRAM) as client:
        client.settimeout(2)
        client.connect((address, PORT))
        client.send(nonce)
        if not verify_delivery(family, nonce, client.recv(1024)):
            raise ValueError("unexpected peer receipt")
    print(f"verified {family.name} {nonce.hex()}", flush=True)
    return nonce.hex()


def inventory(endpoints):
    paths = []
    for family, address in endpoints:
        path = route(address, "-inet6" if family == socket.AF_INET6 else "-inet")
        if path["interface"].startswith(("utun", "lo")):
            raise ValueError("controlled peer must use the ordinary rig network")
        paths.append((path["interface"], path.get("gateway")))
    return sorted(socket.if_nameindex()), paths, route("default"), ipv6_default(), run("/usr/sbin/scutil", "--dns")


def qualify(endpoints):
    baseline = inventory(endpoints)
    for endpoint in endpoints:
        exchange(*endpoint)
    with tempfile.TemporaryDirectory() as directory:
        marker = Path(directory, "console")
        challenge = secrets.token_hex(16)
        print("Interrupt the isolated peer link from the independent console.", flush=True)
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            if all(unreachable(*endpoint) for endpoint in endpoints):
                break
            time.sleep(0.5)
        else:
            raise TimeoutError("both peer paths must be interrupted")
        print(f"From the console while both paths are down: echo {challenge} > {marker}", flush=True)
        deadline = time.monotonic() + 90
        while not marker.exists() and time.monotonic() < deadline:
            time.sleep(0.25)
        if not marker.exists() or marker.read_text().strip() != challenge:
            raise ValueError("missing independent console challenge")
        if not all(unreachable(*endpoint) for endpoint in endpoints):
            raise ValueError("peer path restored before console observation")
        print("Restore the isolated peer link from the console now.", flush=True)
        deadline = time.monotonic() + 90
        for endpoint in endpoints:
            while unreachable(*endpoint):
                if time.monotonic() >= deadline:
                    raise TimeoutError("baseline delivery was not restored")
                time.sleep(0.5)
        if inventory(endpoints) != baseline:
            raise ValueError("restored network inventory differs from baseline")


def unreachable(family, address):
    try:
        exchange(family, address)
    except OSError as error:
        print(f"{family.name} probe: {type(error).__name__} errno={error.errno}", flush=True)
        return True
    return False


def ipv6_default():
    # An isolated IPv6 segment may have only a connected route.
    result = subprocess.run(["/sbin/route", "-n", "get", "-inet6", "default"],
                            capture_output=True, text=True, timeout=5)
    if result.returncode:
        return None
    return tuple(re.findall(r"^\s*(interface|gateway):\s*(\S+)", result.stdout, re.MULTILINE))


def hosted():
    # Probe the configured external resolver through an ordinary application socket.
    dns = run("/usr/sbin/scutil", "--dns")
    interface = route("default")["interface"]
    baseline_delivery(baseline_peer(dns, interface), interface, "hosted IPv4")
    print("IPv6 default route:", ipv6_default() or "unavailable")
    for value in re.findall(r"^\s*nameserver\[\d+\] : (\S+)", dns, re.MULTILINE):
        address = ipaddress.ip_address(value)
        if address.version != 6 or address.is_loopback:
            continue
        try:
            path = route(value, "-inet6")["interface"]
            if not path.startswith(("lo", "utun")):
                baseline_delivery(value, path, "hosted IPv6")
                break
        except (OSError, subprocess.SubprocessError) as error:
            print("Configured IPv6 resolver probe failed:", type(error).__name__)
    else:
        print("No off-tunnel IPv6 resolver receipt")
    print("Hosted inventory only. Controlled dual-stack peer and console drill are unverified.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode", required=True)
    commands.add_parser("hosted")
    for mode in ("peer", "qualify"):
        sub = commands.add_parser(mode)
        sub.add_argument("ipv4", type=ipaddress.IPv4Address)
        sub.add_argument("ipv6", type=ipaddress.IPv6Address)
    args = parser.parse_args()
    if args.mode == "hosted":
        hosted()
    else:
        endpoints = [(socket.AF_INET, str(args.ipv4)), (socket.AF_INET6, str(args.ipv6))]
        if args.mode == "peer":
            peer(endpoints)
        elif os.geteuid() == 0:
            parser.error("run qualification as the ordinary user")
        else:
            qualify(endpoints)
