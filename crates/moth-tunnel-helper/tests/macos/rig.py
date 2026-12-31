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
import struct
import subprocess
import tempfile
import time
from contextlib import ExitStack, suppress

from ci_single_route import baseline_delivery, baseline_peer, route, run

PORT = 40771


def receipt(family, nonce):
    prefix = b"MOTH4" if family == socket.AF_INET else b"MOTH6"
    return prefix + hashlib.sha256(prefix + nonce).digest()[:11]


def verify_delivery(family, nonce, reply):
    return reply == receipt(family, nonce)


def answer_tcp(listener):
    client, source = listener.accept()
    with client:
        client.settimeout(2)
        with client.makefile("rb") as stream:
            nonce = stream.read(16)
        if len(nonce) == 16:
            print(f"received TCP {listener.family.name} {nonce.hex()} {source[0]}", flush=True)
            client.sendall(receipt(listener.family, nonce))


def dns_answer(query, ipv4, ipv6):
    # A single IN question for <128-bit challenge>.moth.test. Ignore EDNS
    # options when emitting the small authoritative answer with a zero TTL.
    if len(query) < 60:
        return None
    ident, flags, questions, answers, authorities, _ = struct.unpack_from("!6H", query)
    if flags & 0xf800 or (questions, answers, authorities) != (1, 0, 0):
        return None
    question = re.match(rb" ([0-9a-f]{32})\x04moth\x04test\x00", query[12:], re.I)
    if question is None:
        return None
    end = 12 + question.end()
    if len(query) < end + 4:
        return None
    qtype, qclass = struct.unpack_from("!HH", query, end)
    if qtype not in (1, 28) or qclass != 1:
        return None
    rdata = ipaddress.ip_address(ipv4 if qtype == 1 else ipv6).packed
    header = struct.pack("!6H", ident, 0x8400 | (flags & 0x0100), 1, 1, 0, 0)
    answer = struct.pack("!HHHIH", 0xc00c, qtype, 1, 0, len(rdata)) + rdata
    return question[1].decode().lower(), qtype, header + query[12:end + 4] + answer


def peer(endpoints, dns_port=None):
    with ExitStack() as stack:
        listeners = []
        resolvers = set()
        for family, address in endpoints:
            for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM):
                listener = stack.enter_context(socket.socket(family, kind))
                if family == socket.AF_INET6:
                    listener.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
                listener.bind((address, PORT))
                if kind == socket.SOCK_STREAM:
                    listener.listen()
                listeners.append(listener)
            if dns_port is not None:
                resolver = stack.enter_context(socket.socket(family, socket.SOCK_DGRAM))
                if family == socket.AF_INET6:
                    resolver.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
                resolver.bind((address, dns_port))
                resolvers.add(resolver)
                listeners.append(resolver)
        print("peer ready on both families", flush=True)
        while True:
            for listener in select.select(listeners, [], [])[0]:
                if listener.type == socket.SOCK_STREAM:
                    try:
                        answer_tcp(listener)
                    except (TimeoutError, ConnectionError):
                        pass
                    continue
                if listener in resolvers:
                    query, source = listener.recvfrom(4096)
                    answer = dns_answer(query, endpoints[0][1], endpoints[1][1])
                    if answer is not None:
                        label, _, reply = answer
                        print(f"received DNS {listener.family.name} {label} {source[0]}", flush=True)
                        listener.sendto(reply, source)
                    continue
                nonce, source = listener.recvfrom(1024)
                if len(nonce) == 16:
                    print(f"received UDP {listener.family.name} {nonce.hex()} {source[0]}", flush=True)
                    listener.sendto(receipt(listener.family, nonce), source)


def endpoint(address, port):
    return f"[{address}]:{port}" if ":" in address else f"{address}:{port}"


def exchange(family, address, kind=socket.SOCK_DGRAM, *, nonce=None, context=None):
    if nonce is None:
        nonce = secrets.token_bytes(16)
    if context:
        label = (f"{context} nonce={nonce.hex()} family={family.name} kind={kind.name} "
                 f"destination={endpoint(address, PORT)}")
    with socket.socket(family, kind) as client:
        client.settimeout(2)
        started = time.monotonic()
        stage = "connect"
        try:
            client.connect((address, PORT))
            if context:
                local = "unavailable"
                with suppress(OSError):
                    local = endpoint(*client.getsockname()[:2])
                print(f"probe {label} local={local}", flush=True)
            stage = "send"
            client.sendall(nonce)
            stage = "recv"
            if kind == socket.SOCK_STREAM:
                with client.makefile("rb") as stream:
                    reply = stream.read(16)
            else:
                reply = client.recv(1024)
            if not verify_delivery(family, nonce, reply):
                raise ValueError("unexpected peer receipt")
        except (OSError, ValueError):
            if context:
                with suppress(OSError, ValueError):
                    print(f"probe failed {label} stage={stage} elapsed={time.monotonic() - started:.3f}s",
                          flush=True)
            raise
    print(f"verified {family.name} {kind.name} {nonce.hex()}", flush=True)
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
    probes = [(*endpoint, kind) for endpoint in endpoints
              for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM)]
    for probe in probes:
        exchange(*probe)
    with tempfile.TemporaryDirectory() as directory:
        marker = Path(directory, "console")
        challenge = secrets.token_hex(16)
        print("Interrupt the isolated peer link from the independent console.", flush=True)
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            if all(unreachable(*probe) for probe in probes):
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
        if not all(unreachable(*probe) for probe in probes):
            raise ValueError("peer path restored before console observation")
        print("Restore the isolated peer link from the console now.", flush=True)
        deadline = time.monotonic() + 90
        for probe in probes:
            while unreachable(*probe):
                if time.monotonic() >= deadline:
                    raise TimeoutError("baseline delivery was not restored")
                time.sleep(0.5)
        if inventory(endpoints) != baseline:
            raise ValueError("restored network inventory differs from baseline")


def unreachable(family, address, kind=socket.SOCK_DGRAM):
    try:
        exchange(family, address, kind)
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
        if mode == "peer":
            sub.add_argument("--dns-port", type=int)
        sub.add_argument("ipv4", type=ipaddress.IPv4Address)
        sub.add_argument("ipv6", type=ipaddress.IPv6Address)
    args = parser.parse_args()
    if args.mode == "hosted":
        hosted()
    else:
        endpoints = [(socket.AF_INET, str(args.ipv4)), (socket.AF_INET6, str(args.ipv6))]
        if args.mode == "peer":
            peer(endpoints, args.dns_port)
        elif os.geteuid() == 0:
            parser.error("run qualification as the ordinary user")
        else:
            qualify(endpoints)
