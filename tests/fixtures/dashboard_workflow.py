"""Exercise independent terminal clients and a controlled HTTP/SOCKS data path."""

import contextlib
import fcntl
import http.server
import json
import os
import pty
import re
import select
import signal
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


def screen(raw):
    rows = [[" "] * 140 for _ in range(30)]
    row, column = 0, 0
    for token in re.split(r"(\x1b\[[0-?]*[ -/]*[@-~])", raw.decode(errors="ignore")):
        if token.startswith("\x1b["):
            if token.endswith(("H", "f")):
                position = (token[2:-1] or "1;1").split(";")
                row, column = (int(value or "1") - 1 for value in (position + ["1"])[:2])
            elif token == "\x1b[2J":
                rows = [[" "] * 140 for _ in range(30)]
            continue
        for character in token:
            if character == "\r":
                column = 0
            elif character == "\n":
                row += 1
            elif character.isprintable() and 0 <= row < 30 and 0 <= column < 140:
                rows[row][column] = character
                column += 1
    return "\n".join("".join(row) for row in rows)


@contextlib.contextmanager
def dashboard(binary, env, expected=("Fixture",), private=(), *, interrupt=False, inspect=False):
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
                return screen(stream)

            until(read, lambda visible: all(item in visible for item in expected))
            assert all(item.encode() not in stream for item in private)
            finished = threading.Event()

            def drain():
                while not finished.is_set():
                    if select.select([master], [], [], 0.1)[0]:
                        os.read(master, 16384)

            def keypress(key):
                os.write(master, key)

            if inspect:
                yield keypress, read
            else:
                reader = threading.Thread(target=drain, daemon=True)
                reader.start()
                yield keypress
            if interrupt:
                tui.send_signal(signal.SIGINT)
            else:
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
        assert out.returncode == (0 if ok else 1), (args[0], out.returncode, out.stderr)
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

    with dashboard(binary, env, expected=("Daemon unavailable",)):
        pass
    assert not (root / "run").exists()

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
        tls.entered.clear()
        idle_generation = observe()["generation"]
        cli(
            "ping", "--profile", profile, "--method", "proxy",
            "--origin", f"https://127.0.0.1:{tls.server_port}", ok=False,
        )
        assert observe()["generation"] == idle_generation
        assert not tls.entered.is_set()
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
            assert active["observations"]["check_progress"] == "idle"
            assert "Last check       Untested\nCheck progress   Idle" in cli("observe")
            assert not tls.entered.is_set()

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
            via_proxy = cli(
                "ping", "--profile", profile, "--method", "proxy",
                "--origin", f"https://127.0.0.1:{tls.server_port}",
            )
            assert via_proxy.startswith("Via proxy ") and " ms at " in via_proxy
            assert observe()["observations"]["check"]["elapsed_ms"] is not None
            assert check(bad_tls, False)["outcome"] == "connection"
            tls.code = 302
            assert check(tls, False)["outcome"] == "response"
            tls.code = 204
            tls.delay = True
            timed_out = check(tls, False)
            assert timed_out["outcome"] == "timeout"
            local_ready = observe()["ready_at_unix_ms"]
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
                pending = observe()
                assert pending["phase"] == "connected"
                assert pending["ready_at_unix_ms"] == local_ready
                assert pending["observations"]["check_progress"] == "checking"
                assert pending["observations"]["check"] == timed_out
                timestamp = timed_out["observed_at_unix_ms"]
                private = f"127.0.0.1:{tls.server_port}"
                cli_view = cli("observe")
                assert re.search(r"Last check +Timed out · \d+ (?:ms|s) ago", cli_view)
                assert "Check progress   Checking" in cli_view
                assert private not in cli_view
                with dashboard(
                    binary, env,
                    expected=(
                        "Fixture",
                        f"Local ready: {local_ready}",
                        f"Check: Timeout at {timestamp} (",
                        "ms ago)",
                        "Check progress: Checking",
                    ),
                    private=(private,),
                ):
                    pass
                after_pending_quit = observe()
                assert after_pending_quit["observations"]["check_progress"] == "checking"
                assert after_pending_quit["observations"]["check"] == timed_out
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
            restarted = until(
                observe,
                lambda s: s["phase"] == "connected" and s["profile"]["id"] == profile,
            )

        after_quit = observe()
        assert after_quit["phase"] == "connected"
        assert after_quit["generation"] == restarted["generation"]
        assert after_quit["profile"] == restarted["profile"]
        with dashboard(binary, env, interrupt=True):
            pass
        after_interrupt = observe()
        assert after_interrupt["phase"] == "connected"
        assert after_interrupt["generation"] == after_quit["generation"]
        assert after_interrupt["profile"] == after_quit["profile"]
        cli("down")
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("127.0.0.1", listener))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        verify(Path(directory), sys.argv[1])
