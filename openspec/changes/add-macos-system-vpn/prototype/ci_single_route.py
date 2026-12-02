"""One-route utun trial for a disposable GitHub-hosted Mac."""

import errno
import fcntl
import json
import os
import re
import secrets
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack
from pathlib import Path

DEST = "198.51.100.77"
LOCAL = "192.0.2.17"
REMOTE = "192.0.2.18"


def run(*args):
    return subprocess.check_output(args, text=True, timeout=8)


def route(destination):
    fields = {}
    for line in run("/sbin/route", "-n", "get", destination).splitlines():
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


def receive_tunnel(helper, cleanup):
    client, server = socket.socketpair()
    with client, server:
        client.settimeout(8)
        client.sendall(b"F")
        client.shutdown(socket.SHUT_WR)
        lifetime, helper_lifetime = socket.socketpair()
        with helper_lifetime:
            process = subprocess.Popen(
                ["sudo", "-n", helper], stdin=server, stdout=helper_lifetime
            )

        def release():
            with lifetime:
                lifetime.sendall(b"D")
                assert process.wait(timeout=5) == 0, "helper release failed"

        cleanup.callback(release)
        server.close()
        data, fds, flags, _ = socket.recv_fds(client, 1, 1)
        assert data == b"+" and len(fds) == 1 and not flags & socket.MSG_CTRUNC
        # Darwin kernel-control sockets do not support Python's default
        # socket-family autodetection for an inherited descriptor.
        return socket.socket(
            socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL, fileno=fds[0]
        )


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


def trial(helper, xray, sig):
    baseline = route(DEST)
    assert not has_explicit_host_route(baseline), "fixture route already exists"
    default = route("default")
    dns = run("/usr/sbin/scutil", "--dns")
    before = dict(socket.if_nameindex()).values()
    with ExitStack() as cleanup:
        tunnel = cleanup.enter_context(receive_tunnel(helper, cleanup))
        name = (
            tunnel.getsockopt(socket.SYSPROTO_CONTROL, 2, 32).split(b"\0")[0].decode()
        )
        assert re.fullmatch(r"utun\d+", name) and name not in before
        run(
            "sudo",
            "-n",
            "/sbin/ifconfig",
            name,
            "inet",
            LOCAL,
            REMOTE,
            "netmask",
            "255.255.255.255",
            "up",
        )
        peer = cleanup.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        peer.bind(("127.0.0.1", 0))
        peer.settimeout(0.25)
        port = peer.getsockname()[1]
        directory = cleanup.enter_context(tempfile.TemporaryDirectory())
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
        run("sudo", "-n", "/sbin/route", "-n", "add", "-host", DEST, "-interface", name)
        cleanup.callback(
            run,
            "sudo",
            "-n",
            "/sbin/route",
            "-n",
            "delete",
            "-host",
            DEST,
            "-interface",
            name,
        )
        assert route(DEST)["interface"] == name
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
        stop(engine, sig)
        assert sig != signal.SIGKILL or engine.returncode == -signal.SIGKILL
    deadline = time.monotonic() + 5
    while name in dict(socket.if_nameindex()).values() and time.monotonic() < deadline:
        time.sleep(0.1)
    assert name not in dict(socket.if_nameindex()).values(), "utun still present"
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
    print(
        f"{sig.name}: ordinary-user Xray, negative control, routed UDP echo, reap and restoration passed",
        flush=True,
    )


if __name__ == "__main__":
    ordinary_user_probe()
    for termination in (signal.SIGTERM, signal.SIGKILL):
        trial(*sys.argv[1:], termination)
