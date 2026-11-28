"""Exercise independent terminal clients and a controlled HTTP/SOCKS data path."""

import contextlib
import fcntl
import http.server
import json
import os
import pty
import select
import socket
import ssl
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
import uuid
from pathlib import Path

from profile_peer import certificate, port, process, wait_port


class Origin(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self):
        self.server.entered.set()
        if self.server.delay:
            self.server.release.wait(15)
        self.send_response(self.server.code)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Length", "131073")
        self.end_headers()
        self.wfile.write(b"x" * 131072)
        self.server.entered.set()
        self.server.release.wait(6)
        self.wfile.write(b".")

    def log_message(self, *args):
        pass


@contextlib.contextmanager
def origin(cert=None, key=None):
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server:
        if cert:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(cert, key)
            server.socket = context.wrap_socket(server.socket, server_side=True)
        server.code = 204
        server.delay = False
        server.entered, server.release = threading.Event(), threading.Event()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield server
        finally:
            server.release.set()
            server.shutdown()


def until(read, accept, seconds=6):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = read()
        if accept(value):
            return value
        time.sleep(0.05)
    raise AssertionError("Timed out waiting for fixture state")


@contextlib.contextmanager
def dashboard(binary, env):
    master, slave = pty.openpty()
    original = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 140, 0, 0))
    with subprocess.Popen(
        [binary, "tui"], env=env, stdin=slave, stdout=slave, stderr=slave
    ) as tui:
        try:
            stream = bytearray()

            def read():
                if select.select([master], [], [], 0.1)[0]:
                    stream.extend(os.read(master, 16384))
                return stream

            until(read, lambda data: b"Fixture" in data)
            finished = threading.Event()

            def drain():
                while not finished.is_set():
                    if select.select([master], [], [], 0.1)[0]:
                        os.read(master, 16384)

            reader = threading.Thread(target=drain, daemon=True)
            reader.start()
            yield lambda key: os.write(master, key)
            os.write(master, b"q")
            assert tui.wait(3) == 0
            assert original == termios.tcgetattr(slave)
        finally:
            if tui.poll() is None:
                tui.terminate()
                try:
                    tui.wait(5)
                except subprocess.TimeoutExpired:
                    tui.kill()
                    tui.wait(3)
            if "reader" in locals():
                finished.set()
                reader.join(1)
            os.close(master)
            os.close(slave)


def verify(root, binary):
    env = dict(
        os.environ,
        MOTH_CATALOG_DIR=str(root / "catalog"),
        MOTH_RUNTIME_DIR=str(root / "run"),
        TMPDIR=str(root),
    )
    key, cert = certificate(root)
    env["SSL_CERT_FILE"] = str(cert)

    def cli(*args, ok=True):
        out = subprocess.run(
            [binary, *args],
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        assert (out.returncode == 0) == ok, (args[0], out.stderr)
        return out.stdout.strip()

    def observe():
        return json.loads(cli("observe", "--json"))

    def config(proto, outbound, listener):
        p = root / (proto + ".json")
        p.write_text(
            json.dumps(
                {
                    "inbounds": [
                        {"listen": "127.0.0.1", "protocol": proto, "port": listener}
                    ],
                    "outbounds": [
                        {
                            "protocol": "vless",
                            "settings": {
                                "address": "127.0.0.1",
                                "port": outbound,
                                "id": user,
                                "encryption": "none",
                            },
                        }
                    ],
                }
            )
        )
        return str(p)

    user = str(uuid.uuid4())
    remote, listener = port(), port()
    with contextlib.ExitStack() as stack:
        plain = stack.enter_context(origin())
        tls = stack.enter_context(origin(cert, key))
        untrusted = root / "untrusted"
        untrusted.mkdir()
        other_key, other_cert = certificate(untrusted)
        bad_tls = stack.enter_context(origin(other_cert, other_key))
        cfg = root / "peer.json"
        cfg.write_text(
            json.dumps(
                {
                    "inbounds": [
                        {
                            "listen": "127.0.0.1",
                            "protocol": "vless",
                            "port": remote,
                            "settings": {
                                "clients": [{"id": user}],
                                "decryption": "none",
                            },
                        }
                    ],
                    "outbounds": [
                        {
                            "protocol": "freedom",
                            "settings": {
                                "finalRules": [
                                    {
                                        "action": "allow",
                                        "ip": ["127.0.0.1"],
                                        "port": ",".join(
                                            map(
                                                str,
                                                [
                                                    plain.server_port,
                                                    tls.server_port,
                                                    bad_tls.server_port,
                                                ],
                                            )
                                        ),
                                    }
                                ]
                            },
                        }
                    ],
                }
            )
        )
        peer = stack.enter_context(process("xray", "run", "-config", cfg))
        wait_port(remote, peer)
        daemon = subprocess.Popen([binary, "__daemon"], env=env)

        def shutdown():
            daemon.terminate()
            daemon.wait(8)
            assert not (root / "run/control.sock").exists()
            assert not list(root.glob("moth-config-*"))

        stack.callback(shutdown)
        until(lambda: (root / "run/control.sock").exists(), bool)
        socks = config("socks", remote, listener)
        # Readiness succeeds even when the selected peer is unavailable.
        offline = config("http", port(), listener)
        cli("up", "--config", offline)

        def check(server, ok=True):
            raw = cli(
                "check",
                "--origin",
                f"https://127.0.0.1:{server.server_port}",
                "--json",
                ok=ok,
            )
            assert "127.0.0.1" not in raw
            return json.loads(raw)["observations"]["check"]

        assert check(tls, False)["outcome"] == "connection" and not tls.entered.is_set()
        cli("down")
        http = config("http", remote, listener)
        profile = cli("profile", "add", "--config", http, "--name", "Fixture")
        cli("up", "--config", socks)
        assert check(tls)["outcome"] == "reachable"
        with dashboard(binary, env) as keypress:
            keypress(b"\r")
            active = until(
                observe,
                lambda s: (
                    s["phase"] == "connected"
                    and s["profile"]
                    and s["profile"]["id"] == profile
                ),
            )
            assert active["observations"]["protocol"] == "http"
            assert active["observations"]["check"] is None

            def counters(snapshot):
                return (snapshot["observations"]["traffic"] or {}).get("bytes")

            baseline = until(observe, lambda s: counters(s) is not None)
            initial = counters(baseline)
            with subprocess.Popen(
                [
                    "curl",
                    "-fsS",
                    "--max-time",
                    "8",
                    "--noproxy",
                    "",
                    "--proxy",
                    f"http://127.0.0.1:{listener}",
                    f"http://127.0.0.1:{plain.server_port}/",
                ],
                stdout=subprocess.DEVNULL,
            ) as transfer:
                try:
                    assert plain.entered.wait(3)
                    until(
                        observe,
                        lambda s: (
                            counters(s) is not None
                            and all(
                                counters(s)[field] >= initial[field] + 131072
                                for field in ("sent", "received")
                            )
                        ),
                    )
                finally:
                    plain.release.set()
                assert transfer.wait(3) == 0
            assert check(tls)["elapsed_ms"] is not None
            assert check(bad_tls, False)["outcome"] == "connection"
            tls.code = 302
            assert check(tls, False)["outcome"] == "response"
            tls.code = 204
            tls.delay = True
            assert check(tls, False)["outcome"] == "timeout"
            assert observe()["phase"] == "connected"
            tls.entered.clear()
            with subprocess.Popen(
                [binary, "check", "--origin", f"https://127.0.0.1:{tls.server_port}"],
                env=env,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            ) as waiter:
                assert tls.entered.wait(3)
                waiter.terminate()
                waiter.wait(3)
                cli(
                    "check",
                    "--origin",
                    f"https://127.0.0.1:{tls.server_port}",
                    ok=False,
                )
                assert observe()["phase"] == "connected"
                cli("down")
                tls.release.set()
        assert observe()["phase"] == "disconnected"
        cli("up", "--profile", profile)
        with dashboard(binary, env) as keypress:
            keypress(b"d")
            until(observe, lambda s: s["phase"] == "disconnected")
            # Allow the dashboard to observe the independent daemon transition.
            time.sleep(1.2)
            keypress(b"\r")
            until(
                observe,
                lambda s: s["phase"] == "connected" and s["profile"]["id"] == profile,
            )

        assert observe()["phase"] == "connected"
        cli("down")
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("127.0.0.1", listener))


with tempfile.TemporaryDirectory() as directory:
    verify(Path(directory), sys.argv[1])
