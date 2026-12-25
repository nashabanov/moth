#!/usr/bin/python3
"""Synthetic engine for daemon lifecycle tests."""
import fcntl
import json
import os
from pathlib import Path
import signal
import socket
import sys
import time

root = Path.cwd()
mode = (root / "mode").read_text()
if mode.startswith("owner-loss"):
    # A broken supervisor must not leave the fixture running after the test.
    signal.alarm(12)
    (root / "worker.pid").write_text(str(os.getppid()))
    lease = (root / ("candidate.lease" if mode == "owner-loss-candidate" else "engine.lease")).open("a")
    fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)


def exit_after_closing(connection):
    # Exercise EOF arriving before the process exit is observable.
    connection.shutdown(socket.SHUT_RDWR)
    time.sleep(0.01)
    os._exit(1)


if sys.argv[1] == "version":
    print("Xray", "0.0.0" if mode == "unsupported" else "26.11.9")
    sys.exit(0)
config = json.loads(Path(sys.argv[-1]).read_bytes())
if "-test" in sys.argv:
    if mode in ("paused", "owner-loss-validation", "owner-loss-candidate"):
        (root / "validating").touch()
        while not (root / "resume").exists():
            time.sleep(0.01)
    if mode == "foreign":
        (root / "validating").touch()
        while not (root / "occupied").exists():
            time.sleep(0.01)
    if mode == "invalid":
        print("fixture-secret", file=sys.stderr)
        sys.exit(1)
    if mode == "stall":
        time.sleep(30)
    if mode == "snapshot":
        (root / "input.json").write_text("fixture-secret")
        (root / "xray").unlink()
    sys.exit(0)
with (root / "launches").open("a") as launches:
    print(os.getpid(), file=launches)
if mode == "exit":
    print("fixture-secret " * 10000, file=sys.stderr)
    print("connection refused: trojan://fixture-secret@secret.invalid", file=sys.stderr)
    sys.exit(1)
if mode in ("foreign", "foreign-after-launch"):
    time.sleep(30)
if mode == "delay":
    time.sleep(0.15)
if mode == "owner-loss-drain":
    signal.signal(signal.SIGTERM, lambda *_: (root / "draining").touch())
if mode == "ignore":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    sys.stderr.write("fixture-secret" * 100000)
    sys.stderr.flush()
with socket.socket() as sock:
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    sock.bind(("127.0.0.1",config["inbounds"][0]["port"]))
    sock.listen()
    while True:
        conn, _ = sock.accept()
        with conn:
            if config["inbounds"][0]["protocol"] == "http":
                conn.recv(1024)
                (root / "probe-started").touch()
                if mode == "http-exit-probe":
                    exit_after_closing(conn)
                if mode == "http-pause":
                    time.sleep(30)
                elif mode == "http-truncated":
                    conn.sendall(b"HTTP/1.1 400 Bad Request\r\n")
                elif mode == "http-reject":
                    conn.sendall(b"HTTP/1.1 200 Bad Response\r\n")
                else:
                    conn.sendall(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\nProxy-Connection: close\r\n\r\n")
                continue
            conn.recv(3)
            if mode == "exit-probe":
                exit_after_closing(conn)
            conn.sendall(bytes([5,255 if mode == "reject" else 0]))
            conn.recv(1)
