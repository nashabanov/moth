"""Compare the CLI and terminal dashboard against two loopback HTTPS origins."""

import argparse
import contextlib
import fcntl
import http.server
import json
import os
from pathlib import Path
import pty
import re
import select
import ssl
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
import uuid

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "tests/fixtures"))
from profile_peer import certificate, port, process, wait_port


class Origin(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self):
        server = self.server
        assert self.headers["Host"] == f"127.0.0.1:{server.server_port}"
        server.heads += 1
        if not server.release.wait(30):
            return
        try:
            self.send_response(server.code)
            if server.code == 302:
                self.send_header("Location", server.redirect)
            self.end_headers()
        except (BrokenPipeError, ConnectionResetError, ssl.SSLError):
            pass
        finally:
            server.write_attempted.set()

    def log_message(self, *_args):
        pass


class TLSServer(http.server.ThreadingHTTPServer):
    def get_request(self):
        connection, address = super().get_request()
        try:
            connection.settimeout(3)
            wrapped = self.context.wrap_socket(connection, server_side=True)
            self.handshakes += 1
            return wrapped, address
        except OSError:
            self.tls_errors += 1
            connection.close()
            raise


def tls(root):
    key, cert = certificate(root)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    return ctx, cert


def origin(stack, ctx, code):
    server = stack.enter_context(TLSServer(("127.0.0.1", 0), Origin))
    server.context, server.code = ctx, code
    server.heads = server.handshakes = server.tls_errors = 0
    server.write_attempted = threading.Event()
    server.release = threading.Event()
    server.release.set()
    threading.Thread(target=server.serve_forever, daemon=True).start()
    stack.callback(server.shutdown)
    stack.callback(server.release.set)
    return server


def record(event, **fields):
    print(json.dumps({"event": event, **fields}), flush=True)


def clean_output(raw, private):
    for forbidden in private:
        assert forbidden not in raw, "private fixture data appeared in client output"


def screen(raw):
    """Reconstruct Ratatui's cursor-addressed rows from a fresh PTY transcript."""
    rows = [[" "] * 140 for _ in range(30)]
    row, col = 0, 0
    ansi = re.compile(r"(\x1b\[[0-?]*[ -/]*[@-~])")
    for token in ansi.split(raw.decode(errors="ignore")):
        if token.startswith("\x1b["):
            if token.endswith(("H", "f")):
                positions = (token[2:-1] or "1;1").split(";")
                row, col = (int(value or "1") - 1 for value in (positions + ["1"])[:2])
            elif token.endswith("J") and token[2:-1] == "2":
                rows = [[" "] * 140 for _ in range(30)]
            continue
        for char in token:
            if char == "\r":
                col = 0
            elif char == "\n":
                row += 1
            elif char.isprintable() and 0 <= row < 30 and 0 <= col < 140:
                rows[row][col] = char
                col += 1
    return "\n".join("".join(row) for row in rows)


def dashboard(binary, env, snapshot, private, verify_progress):
    master, slave = pty.openpty()
    try:
        original = termios.tcgetattr(slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 140, 0, 0))
        protocol = snapshot["observations"]["protocol"].upper()
        generation = snapshot["generation"]
        expected = [f"Local ready: {snapshot['ready_at_unix_ms']}"]
        if snapshot.get("identity") is not None:
            expected += [f"generation {generation}   profile", "Local inbound: " + protocol]
        else:
            expected += [f"Connected   generation {generation}", "Protocol: " + protocol]
        result = snapshot["observations"]["check"]
        if result is None:
            expected.append("Check: Untested")
        elif verify_progress:
            expected.append(f"Check: {result['outcome'].title()}")
            expected.append(str(result["observed_at_unix_ms"]))
        else:
            expected.append(f"Check: {result['outcome'].title()} at {result['observed_at_unix_ms']}")
            if result["elapsed_ms"] is not None:
                expected[-1] += f" ({result['elapsed_ms']} ms elapsed)"
        if verify_progress:
            expected.append("Check progress: " + snapshot["observations"]["check_progress"].title())
        with subprocess.Popen([binary, "tui"], env=env, stdin=slave, stdout=slave, stderr=slave) as tui:
            output = bytearray()
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    if select.select([master], [], [], 0.1)[0]:
                        output.extend(os.read(master, 16384))
                    visible = screen(output)
                    if all(text in visible for text in expected):
                        break
                else:
                    raise AssertionError("PTY did not render the expected session fields")
                os.write(master, b"q")
                assert tui.wait(3) == 0, "TUI did not quit cleanly"
                assert original == termios.tcgetattr(slave), "TUI did not restore terminal mode"
                while select.select([master], [], [], 0)[0]:
                    output.extend(os.read(master, 16384))
                clean_output(output, private)
                clean_output(visible.encode(), private)
            finally:
                if tui.poll() is None:
                    tui.kill()
                    tui.wait(2)
    finally:
        os.close(master)
        os.close(slave)


def verify(binary, root, stack, verify_progress):
    context, cert = tls(root)
    untrusted = root / "untrusted"
    untrusted.mkdir()
    bad_context, _ = tls(untrusted)
    a = origin(stack, context, 204)
    b = origin(stack, context, 503)
    url = {a: f"https://127.0.0.1:{a.server_port}", b: f"https://127.0.0.1:{b.server_port}"}
    b.redirect = url[a] + "/fixture-redirect-marker"
    env = dict(os.environ, MOTH_RUNTIME_DIR=str(root / "run"),
               MOTH_CATALOG_DIR=str(root / "catalog"), TMPDIR=str(root),
               SSL_CERT_FILE=str(cert), TERM="xterm-256color")
    credential = str(uuid.uuid4())
    private = tuple(value.encode() for value in (
        "127.0.0.1", "fixture-redirect-marker", credential, str(root),
        "BEGIN CERTIFICATE", "BEGIN PRIVATE KEY",
    ))

    def cli(*args, failure=False):
        p = subprocess.run([binary, *args], env=env, capture_output=True, timeout=16)
        clean_output(p.stdout + p.stderr, private)
        assert (p.returncode != 0) == failure, (args[0], p.returncode)
        if failure:
            assert b"Destination check failed." in p.stderr, "missing sanitized CLI diagnostic"
        assert not p.stderr or failure, "unexpected CLI diagnostic"
        return (json.loads(p.stdout) if "--json" in args else p.stdout), p.returncode

    peer_port, listener = port(), port()
    assert peer_port != listener, "fixture selected duplicate ports"
    peer_file = root / "peer.json"
    peer_file.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "port": peer_port, "protocol": "vless",
                      "settings": {"clients": [{"id": credential}], "decryption": "none"}}],
        "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [
            {"action": "allow", "ip": ["127.0.0.1"], "port": f"{a.server_port},{b.server_port}"},
        ]}}],
    }))
    peer = stack.enter_context(process("xray", "run", "-config", peer_file))
    wait_port(peer_port, peer)
    env_args = [f"{key}={env[key]}" for key in (
        "MOTH_RUNTIME_DIR", "MOTH_CATALOG_DIR", "TMPDIR", "SSL_CERT_FILE",
    )]
    daemon = stack.enter_context(process("env", *env_args, binary, "__daemon"))
    endpoint = root / "run/control.sock"
    deadline = time.monotonic() + 5
    while not endpoint.exists() and daemon.poll() is None and time.monotonic() < deadline:
        time.sleep(0.025)
    assert endpoint.exists(), "fixture daemon did not bind"

    previous = 0
    for protocol in ("socks", "http"):
        b.context, b.code = context, 503
        config = root / f"{protocol}.json"
        config.write_text(json.dumps({
            "inbounds": [{"listen": "127.0.0.1", "protocol": protocol, "port": listener}],
            "outbounds": [{"protocol": "vless", "settings": {
                "address": "127.0.0.1", "port": peer_port,
                "id": credential, "encryption": "none",
            }}],
        }))
        cli("up", "--config", str(config))
        baseline, _ = cli("observe", "--json")
        generation = baseline["generation"]
        ready_at = baseline["ready_at_unix_ms"]
        expected_protocol = "socks5" if protocol == "socks" else protocol
        assert generation > previous and ready_at is not None
        assert baseline["observations"]["protocol"] == expected_protocol
        assert baseline["observations"]["check"] is None
        if verify_progress:
            assert baseline["observations"]["check_progress"] == "idle"
        dashboard(binary, env, baseline, private, verify_progress)
        record("ready", protocol=expected_protocol, generation=generation, tui_match=True)
        previous = generation

        def check(label, target, expected, receipt, tls_errors=0):
            before = (a.heads, b.heads, b.tls_errors, a.handshakes, b.handshakes)
            start = time.monotonic()
            reply, code = cli("check", "--origin", url[target], "--json",
                              failure=expected != "reachable")
            wall_ms = round((time.monotonic() - start) * 1000)
            after = (a.heads, b.heads, b.tls_errors, a.handshakes, b.handshakes)
            counts = tuple(new - old for old, new in zip(before, after))
            assert counts == (*receipt, tls_errors, *receipt), (label, counts)
            observed, _ = cli("observe", "--json")
            status, _ = cli("status", "--json")
            for snapshot in (reply, observed, status):
                assert snapshot["phase"] == "connected"
                assert snapshot["generation"] == generation
                assert snapshot["ready_at_unix_ms"] == ready_at
            result = reply["observations"]["check"]
            assert observed["observations"]["check"] == result
            assert result["outcome"] == expected, (label, result["outcome"])
            assert (result["elapsed_ms"] is not None) == (expected == "reachable")
            if expected == "timeout":
                assert 9500 <= wall_ms <= 12000, (label, wall_ms)
            if verify_progress:
                assert reply["observations"]["check_progress"] == "idle"
                assert observed["observations"]["check_progress"] == "idle"
                human, _ = cli("observe")
                if b"Check progress: Idle" in human:
                    assert str(result["observed_at_unix_ms"]).encode() in human
                else:
                    assert b"Check progress   Idle" in human
                    assert re.search(rb"Last check +[^\n]+ \d+ (?:ms|s|min|h) ago", human)
            dashboard(binary, env, observed, private, verify_progress)
            assert after == (a.heads, b.heads, b.tls_errors, a.handshakes, b.handshakes)
            record("check", protocol=expected_protocol, case=label,
                   generation=generation, outcome=expected, cli_exit=code,
                   elapsed_ms=result["elapsed_ms"], wall_ms=wall_ms, heads_a=counts[0],
                   heads_b=counts[1], tls_errors_b=counts[2],
                   tls_sessions_a=counts[3], tls_sessions_b=counts[4], tui_match=True,
                   local_readiness_unchanged=True, privacy_pass=True)

        check("healthy-a", a, "reachable", (1, 0))
        check("unavailable-b", b, "response", (0, 1))
        check("healthy-a-while-b-unavailable", a, "reachable", (1, 0))
        b.code = 302
        check("redirect-b-to-a", b, "response", (0, 1))
        b.code, b.context = 204, bad_context
        check("untrusted-certificate-b", b, "connection", (0, 0), tls_errors=1)
        b.context, b.code = context, 503
        b.write_attempted.clear()
        b.release.clear()
        try:
            check("held-b", b, "timeout", (0, 1))
            check("fresh-a-after-timeout", a, "reachable", (1, 0))
            fresh, _ = cli("observe", "--json")
            assert not b.write_attempted.is_set(), "old response missed its barrier"
        finally:
            b.release.set()
        assert b.write_attempted.wait(2), "old origin did not attempt its late 503"
        for _ in range(5):
            time.sleep(0.2)
            observed, _ = cli("observe", "--json")
            assert observed["generation"] == generation
            assert observed["observations"]["check"] == fresh["observations"]["check"]
            if verify_progress:
                assert observed["observations"]["check_progress"] == "idle"
        record("late_response", protocol=expected_protocol, generation=generation,
               attempted_status=503, retained_outcome="reachable", samples=5)
        b.code = 204
        check("restored-b", b, "reachable", (0, 1))
        cli("down")
        status, _ = cli("status", "--json")
        assert status["phase"] == "disconnected" and not status["outstanding"]
        record("drained", protocol=expected_protocol, generation=generation)

    daemon.terminate()
    assert daemon.wait(8) == 0, "fixture daemon did not stop cleanly"
    assert not endpoint.exists() and not list(root.glob("moth-config-*"))
    record("daemon_released")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    parser.add_argument("--verify-progress", action="store_true")
    args = parser.parse_args()
    version = subprocess.check_output(["xray", "version"], text=True).splitlines()[0]
    assert version.split()[:2] == ["Xray", "26.11.9"], "requires Xray 26.11.9"
    record("environment", xray=version, os=subprocess.check_output(
        ["sw_vers"], text=True).splitlines(), arch=os.uname().machine,
        topology="loopback", revision=subprocess.check_output(
            ["git", "rev-parse", "--short", "HEAD"], text=True).strip())
    with tempfile.TemporaryDirectory(prefix="moth-origins-") as path, contextlib.ExitStack() as stack:
        verify(os.path.abspath(args.binary), Path(path), stack, args.verify_progress)
