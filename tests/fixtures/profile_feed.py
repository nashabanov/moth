"""Exercise independent subscription clients against an isolated HTTPS origin."""
import base64
import http.server
import json
import os
from pathlib import Path
import signal
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time

from profile_peer import certificate, port

LINK = "vless://01234567-89ab-4def-8123-456789abcdef@localhost:443?security=tls"
SECOND = "trojan://private%2Bpassword@localhost:444?type=ws&path=%2Fsocket"


class Feed(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        mode = self.server.mode
        if mode == "redirect":
            self.send_response(302)
            self.send_header("Location", "/redirected")
            self.end_headers()
            return
        if mode == "drip":
            self.send_response(200)
            self.send_header("Content-Length", str(len(self.server.body)))
            self.end_headers()
            self.server.entered.set()
            try:
                for byte in self.server.body:
                    self.wfile.write(bytes([byte]))
                    if self.server.release.wait(1):
                        break
            except OSError:
                pass
            return
        if mode == "pause":
            self.server.entered.set()
            self.server.release.wait(18)
        self.send_response(200)
        self.send_header("Content-Length", str(len(self.server.body)))
        self.end_headers()
        try:
            self.wfile.write(self.server.body)
        except OSError:
            pass

    def log_message(self, *args):
        pass


def verify(root, server, cert, workflow):
    env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"), MOTH_RUNTIME_DIR=str(root / "run"),
               SSL_CERT_FILE=str(cert), NO_PROXY="localhost,127.0.0.1")
    def cli(*args, secret=None, ok=True, settings=env):
        out = subprocess.run([sys.argv[1], *args], env=settings, input=secret, text=True,
                             capture_output=True, timeout=50)
        output = out.stdout + out.stderr
        for secret_fragment in ("private-token", "private%2Bpassword", "private-password", LINK):
            assert secret_fragment not in output
        assert (out.returncode == 0) == ok, (args[0], args[1], out.stderr)
        return out.stdout.strip()

    url = f"https://localhost:{server.server_port}/private-token"
    def source():
        return cli("subscription", "add", "--stdin", "--name", "Fixture", secret=url)
    sid = source()
    server.mode = "normal"
    server.body = (LINK + "#first\n" + SECOND + "\n" + LINK + "\nvmess://unsupported").encode()
    assert "2 profiles, 1 unsupported" in cli("subscription", "refresh", sid)
    before = cli("profile", "list")
    server.body = base64.b64encode((SECOND + "\n" + LINK + "#changed").encode())
    cli("subscription", "refresh", sid)
    assert cli("profile", "list") == before
    invalid_bodies = (
        b"", b"no!", (LINK + "\nvless://damaged").encode(),
        (LINK + "\ntrojan://private-password@localhost:0").encode(),
        (LINK + "\n").encode() * 1001, b"x" * (2**21 + 1),
    )
    for body in invalid_bodies:
        server.body = body
        cli("subscription", "refresh", sid, ok=False)
        assert cli("profile", "list") == before
    server.mode = "redirect"
    cli("subscription", "refresh", sid, ok=False)
    server.mode = "normal"
    server.body = LINK.encode()
    untrusted = dict(env)
    del untrusted["SSL_CERT_FILE"]
    cli("subscription", "refresh", sid, ok=False, settings=untrusted)
    assert cli("profile", "list") == before
    if workflow:
        config = root / "input.json"
        config.write_text(json.dumps({"inbounds": [{"protocol":"socks","listen":"127.0.0.1","port":port()}],
                                      "outbounds": [{"protocol":"trojan","settings":{"address":"localhost","port":443,"password":"synthetic"}}]}))
        manual = cli("profile", "add", "--config", str(config), "--name", "Manual")
        config.unlink()
        cli("up", "--profile", manual)
        try:
            cli("subscription", "refresh", sid)
            member = next(line.split()[0] for line in cli("profile", "list").splitlines() if sid in line)
            cli("switch", "--profile", member)
            state = json.loads(cli("status", "--json"))
            assert state["profile"] == {"id": member, "revision": 1}
            server.body = SECOND.encode()
            cli("subscription", "refresh", sid)
            assert cli("profile", "list").find(member) == -1
            assert state == json.loads(cli("status", "--json"))
            cli("down")
        finally:
            # LOCAL_PEERPID on Darwin identifies the peer on this fixture's private socket.
            with socket.socket(socket.AF_UNIX) as peer:
                peer.connect(str(root / "run/control.sock"))
                os.kill(peer.getsockopt(0, 0x002), signal.SIGTERM)
            deadline = time.monotonic() + 8
            while (root / "run/control.sock").exists() and time.monotonic() < deadline:
                time.sleep(.02)
            assert not (root / "run/control.sock").exists()
        return
    for action in ("refresh", "remove", "timeout"):
        server.mode = "drip" if action == "timeout" else "pause"
        server.entered.clear()
        server.release.clear()
        with subprocess.Popen([sys.argv[1], "subscription", "refresh", sid], env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as pending:
            try:
                assert server.entered.wait(4)
                server.mode = "normal"
                if action == "timeout":
                    assert pending.wait(17) != 0
                else:
                    cli("subscription", action, sid)
            finally:
                server.release.set()
            assert pending.wait(3) != 0
        if action == "remove":
            assert not cli("profile", "list")
            sid = source()
            cli("subscription", "refresh", sid)
        assert len(cli("profile", "list").splitlines()) == 1


with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Feed) as server:
    root = Path(directory)
    key, cert = certificate(root)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    server.entered, server.release = threading.Event(), threading.Event()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        verify(root, server, cert, len(sys.argv) > 2)
    finally:
        server.release.set()
        server.shutdown()
