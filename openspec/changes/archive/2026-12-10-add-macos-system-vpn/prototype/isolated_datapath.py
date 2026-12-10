"""Exercise the Darwin Xray packet path using a Unix datagram pair and loopback."""

import json
import secrets
import socket
import struct
import subprocess
import tempfile
import time
from pathlib import Path


def ipv4_checksum(header):
    total = sum(struct.unpack("!10H", header))
    while total >> 16:
        total = (total & 65535) + (total >> 16)
    return 65535 ^ total


with (
    tempfile.TemporaryDirectory() as directory,
    socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as peer,
):
    peer.bind(("127.0.0.1", 0))
    peer.settimeout(0.1)
    port = peer.getsockname()[1]
    config = {
        "log": {"loglevel": "none"},
        "inbounds": [
            {
                "protocol": "tun",
                "settings": {
                    "name": "utun99",
                    "mtu": 1500,
                    "autoOutboundsInterface": "",
                },
            }
        ],
        "outbounds": [
            {"protocol": "freedom", "settings": {"redirect": f"127.0.0.1:{port}"}}
        ],
    }
    path = Path(directory) / "config.json"
    path.write_text(json.dumps(config))
    nonce = secrets.token_bytes(16)
    src, dst = map(socket.inet_aton, ("192.0.2.2", "198.51.100.1"))
    header = struct.pack(
        "!BBHHHBBH4s4s", 69, 0, 28 + len(nonce), 1, 0, 64, 17, 0, src, dst
    )
    udp = struct.pack("!HHHH", 41001, port, 8 + len(nonce), 0) + nonce
    frame = (
        struct.pack("!I", socket.AF_INET)
        + header[:10]
        + struct.pack("!H", ipv4_checksum(header))
        + header[12:]
        + udp
    )
    injector, engine_socket = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM)
    with injector, engine_socket:
        injector.settimeout(0.5)
        engine = subprocess.Popen(
            ["/opt/homebrew/opt/xray/libexec/xray", "run", "-config", str(path)],
            stdin=engine_socket,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            env={"XRAY_TUN_FD": "0"},
            cwd=directory,
        )
        engine_socket.close()
        try:
            end = time.monotonic() + 4
            while time.monotonic() < end:
                assert engine.poll() is None, ("engine exit", engine.returncode)
                injector.send(frame)
                try:
                    payload, addr = peer.recvfrom(1024)
                except TimeoutError:
                    continue
                assert payload == nonce and addr[0] == "127.0.0.1"
                peer.sendto(payload, addr)
                reply = injector.recv(2048)
                udp_offset = 4 + 4 * (reply[4] & 15)
                assert (
                    reply[:4] == frame[:4]
                    and reply[16:20] == dst
                    and reply[20:24] == src
                )
                assert reply[13] == 17 and struct.unpack(
                    "!HH", reply[udp_offset : udp_offset + 4]
                ) == (port, 41001)
                assert reply[udp_offset + 8 :] == nonce
                print(
                    "Independent loopback receipt and matching reverse IPv4/UDP TUN frame"
                )
                break
            else:
                raise RuntimeError("no loopback receipt")
        finally:
            if engine.poll() is None:
                engine.terminate()
            try:
                engine.wait(timeout=2)
            except subprocess.TimeoutExpired:
                engine.kill()
                engine.wait(timeout=2)
            print("Xray reaped", engine.returncode)
