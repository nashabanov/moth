#!/usr/bin/python3
"""Bounded synthetic Xray with stage barriers on loopback."""
import fcntl
import json
import os
from pathlib import Path
import signal
import socket
import sys
import time

root = Path.cwd()
deadline = time.monotonic() + 30


def checkpoint():
    if ((root / "stop-all").exists() or time.monotonic() >= deadline
            or (attempt / "exit").exists()):
        os._exit(1)


def wait_for(path):
    while not path.exists():
        checkpoint()
        time.sleep(0.01)


if sys.argv[1] == "version":
    print("Xray 26.11.9")
    sys.exit(0)

config = json.loads(Path(sys.argv[-1]).read_bytes())
port = config["inbounds"][0]["port"]
stage = "validation" if "-test" in sys.argv else "engine"
control = root / f"{port}-{stage}"
generation = 0
while True:
    attempt = control.with_name(f"{control.name}-{generation}")
    try:
        attempt.mkdir()
        break
    except FileExistsError:
        generation += 1

with (attempt / "lease").open("w") as lease:
    fcntl.flock(lease, fcntl.LOCK_EX)
    (attempt / "entered").touch()
    if stage == "validation":
        if (root / f"{port}-pause-validation").exists():
            wait_for(attempt / "release")
        sys.exit(0)

    def drain(*_):
        (attempt / "draining").touch()
        if (root / f"{port}-pause-drain").exists():
            wait_for(attempt / "release")
        os._exit(0)

    signal.signal(signal.SIGTERM, drain)
    with socket.socket() as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        listener.bind(("127.0.0.1", port))
        listener.listen()
        listener.settimeout(0.05)
        (attempt / "listening").touch()
        while True:
            checkpoint()
            if (attempt / "exit").exists():
                os._exit(1)
            try:
                connection, _ = listener.accept()
            except socket.timeout:
                continue
            with connection:
                connection.settimeout(0.05)
                try:
                    if len(connection.recv(3)) == 3:
                        (attempt / "probing").touch()
                        if (root / f"{port}-pause-probe").exists():
                            wait_for(attempt / "release")
                        connection.sendall(b"\x05\x00")
                        while connection.recv(1):
                            checkpoint()
                except (socket.timeout, BrokenPipeError, ConnectionResetError):
                    pass
