"""Verify two loopback Xray peers against distinguishable, TLS-verified origins."""
import contextlib
import fcntl
import http.server
import json
import os
from pathlib import Path
import pty
import re
import select
import shlex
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

sys.dont_write_bytecode = True
from profile_peer import port, process, wait_port


def run(*args, **kwargs):
    return subprocess.run(args, capture_output=True, timeout=15, **kwargs)


def credentials(root):
    def openssl(*args):
        result = run("openssl", *args, cwd=root)
        assert result.returncode == 0, "fixture certificate generation failed"

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=Moth fixture CA", "-keyout", "ca.key", "-out", "ca.pem",
            "-addext", "basicConstraints=critical,CA:TRUE")
    openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=connectivitycheck.gstatic.com",
            "-keyout", "origin.key", "-out", "origin.csr")
    (root / "san").write_text("subjectAltName=DNS:connectivitycheck.gstatic.com\nextendedKeyUsage=serverAuth\n")
    openssl("x509", "-req", "-in", "origin.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
            "-CAcreateserial", "-days", "1", "-extfile", "san", "-out", "origin.pem")


class Origin(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self):
        self.server.receipts.append((self.command, self.path, self.headers.get("Host")))
        self.server.received.set()
        self.server.release.wait(timeout=14)
        try:
            self.send_response(self.server.code)
            self.end_headers()
        finally:
            self.server.reply_attempted.set()

    def log_message(self, *_args):
        pass


def peer(root, name, stack, local_port):
    origin = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(root / "origin.pem", root / "origin.key")
    origin.socket = context.wrap_socket(origin.socket, server_side=True)
    origin.receipts, origin.received, origin.release = [], threading.Event(), threading.Event()
    origin.reply_attempted = threading.Event()
    origin.release.set()
    origin.code = 204
    threading.Thread(target=origin.serve_forever, daemon=True).start()
    stack.callback(origin.server_close)
    stack.callback(origin.shutdown)
    remote, user = port(), str(uuid.uuid4())
    server = root / f"{name}-server.json"
    server.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "port": remote, "protocol": "vless",
                      "settings": {"clients": [{"id": user}], "decryption": "none"}}],
        "outbounds": [{"protocol": "freedom", "settings": {
            "redirect": f"127.0.0.1:{origin.server_port}",
            "finalRules": [{"action": "allow", "ip": ["127.0.0.1"], "port": str(origin.server_port)}]}}]}))
    engine = stack.enter_context(process("xray", "run", "-config", server))
    origin.peer_process = engine
    wait_port(remote, engine)
    client = root / f"{name}.json"
    client.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "port": local_port, "protocol": "socks"}],
        "outbounds": [{"protocol": "vless", "settings": {"address": "127.0.0.1", "port": remote,
                                                         "id": user, "encryption": "none"}}]}))
    client.chmod(0o600)
    return origin


def screen(raw):
    rows = [[" "] * 140 for _ in range(30)]
    row, column = 0, 0
    for token in re.split(r"(\x1b\[[0-?]*[ -/]*[@-~])", raw.decode(errors="ignore")):
        if token.startswith("\x1b["):
            if token.endswith(("H", "f")):
                position = (token[2:-1] or "1;1").split(";")
                row, column = (int(value or "1") - 1 for value in (position + ["1"])[:2])
            elif token.endswith("A"):
                row = max(0, row - int(token[2:-1] or "1"))
            elif token.endswith("G"):
                column = int(token[2:-1] or "1") - 1
            elif token == "\x1b[2K" and 0 <= row < len(rows):
                rows[row] = [" "] * 140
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


class Terminal:
    def __init__(self, binary, args, env, prefix=b'', stdout=None):
        self.master, self.slave = pty.openpty()
        self.resize(24, 80)
        self.original = termios.tcgetattr(self.slave)
        os.write(self.slave, prefix)
        self.child = subprocess.Popen([binary, *args], env=env, stdin=self.slave, stdout=self.slave if stdout is None else stdout, stderr=self.slave)
        self.buffer = bytearray()
        self.finished = threading.Event()
        self.reader = threading.Thread(target=self.drain, daemon=True)
        self.reader.start()

    def drain(self):
        while not self.finished.is_set():
            if select.select([self.master], [], [], .05)[0]:
                self.buffer.extend(os.read(self.master, 16384))

    def resize(self, rows, cols):
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def send(self, data):
        os.write(self.master, data)

    def expect(self, needle):
        deadline = time.monotonic() + 8
        while needle.decode() not in screen(self.buffer):
            assert time.monotonic() < deadline and self.child.poll() is None, f"terminal did not show {needle!r}"
            time.sleep(.03)

    def close(self):
        try:
            if self.child.poll() is None:
                self.child.terminate()
                try:
                    self.child.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    self.child.kill()
                    self.child.wait(timeout=3)
            assert termios.tcgetattr(self.slave) == self.original
        finally:
            self.finished.set()
            self.reader.join(1)
            os.close(self.master)
            os.close(self.slave)


def workflow(root, stack):
    binary = sys.argv[1]
    credentials(root)
    shared = port()
    a, b = [peer(root, name, stack, shared) for name in ("office", "home")]
    editor = root / "editor.py"
    editor.write_text("import os,pathlib,sys\npathlib.Path(sys.argv[1]).write_text(os.environ['DOC'])\n")
    catalog = root / "catalog"
    env = dict(os.environ, TERM="xterm", NO_COLOR="1", MOTH_RUNTIME_DIR=str(root / "run"),
               MOTH_CATALOG_DIR=str(catalog), SSL_CERT_FILE=str(root / "ca.pem"), TMPDIR=str(root),
               VISUAL=shlex.join([sys.executable, str(editor)]))
    cli = lambda *args: run(binary, *args, env=env, text=True)
    status = lambda: json.loads(cli("status", "--json").stdout)
    doc = "".join(f"[profiles.{n}]\nfile={json.dumps(str(root / (n + '.json')))}\n" for n in ("home","office"))

    def terminal(args, stdout=None, **extra):
        term = Terminal(binary, args, dict(env, **extra), stdout=stdout)
        stack.callback(term.close)
        return term

    def edit(document, valid=True):
        term = terminal(["edit"], DOC=document)
        if not valid:
            term.expect(b"Reopen draft")
            term.send(b"n\n")
        assert term.child.wait(timeout=8) == (0 if valid else 1)

    empty = terminal([], DOC=doc)
    empty.expect(b"profiles.")
    empty.send(b"e")
    empty.expect(b"office")
    empty.send(b"q")
    assert empty.child.wait(timeout=5) == 0
    cancelled = terminal(["ping"])
    cancelled.expect(b"Choose a profile to verify")
    cancelled.send(b"j")
    cancelled.expect(b"> office")
    cancelled.send(b"k")
    cancelled.expect(b"> home")
    cancelled.send(b"/qpd")
    cancelled.expect(b"No matching profiles")
    cancelled.send(b"\x1b")
    cancelled.expect(b"> home")
    cancelled.send(b"\x03")
    assert cancelled.child.wait(timeout=5) == 130 and not (root/"run/control.sock").exists()
    daemon = stack.enter_context(process_with_env(binary, env))
    selector = terminal(["up"])
    selector.expect(b"office")
    selector.send(b"/office\r")
    time.sleep(.15)
    selector.send(b"\r")
    assert selector.child.wait(timeout=10) == 0
    initial = status()
    assert initial["name"] == "office" and initial["endpoint"].endswith(f":{shared}")
    dashboard = terminal([])
    dashboard.expect(b"office")
    dashboard.resize(12, 40)
    dashboard.send(b"q")
    assert dashboard.child.wait(timeout=5) == 0
    assert status()["generation"] == initial["generation"]
    reopened = terminal([])
    reopened.expect(b"[active]")
    reopened.send(b"/office\r")
    reopened.send(b"l")
    reopened.expect(b"Configuration accepted")
    reopened.send(b"\x1b")
    reopened.expect(b"[active]")
    reopened.send(b"q")
    assert reopened.child.wait(timeout=5) == 0
    edit("[profiles.office]\nurl='invalid-secret'\n", valid=False)
    assert status()["name"] == "office"
    active = cli("ping","office")
    assert active.returncode == 0, active.stderr
    assert a.receipts == [("HEAD","/generate_204","connectivitycheck.gstatic.com")]
    independent = cli("ping","home")
    assert independent.returncode == 0, independent.stderr
    assert b.receipts == a.receipts and status()["generation"] == initial["generation"]
    bad_tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    bad_tls.load_cert_chain(root / "ca.pem", root / "ca.key")
    normal = b.socket.context
    normal.set_servername_callback(lambda sock, _name, _ctx: setattr(sock, "context", bad_tls))
    try:
        assert cli("ping", "home").returncode == 1 and len(b.receipts) == 1
    finally:
        normal.set_servername_callback(None)
    b.release.clear()
    try:
        start = time.monotonic()
        assert cli("ping", "home").returncode == 1 and time.monotonic() - start < 15
        assert status()["generation"] == initial["generation"]
    finally:
        b.release.set()
    b.code = 302
    assert cli("ping","home").returncode == 1
    b.code = 204
    b.received.clear()
    b.release.clear()
    pending = subprocess.Popen([binary,"ping","home"],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        assert b.received.wait(timeout=8)
        assert cli("ping","office").returncode == 1
        # Send traffic through the still-serving primary listener while the other HEAD is held.
        traffic = run("curl","-fsSI","--max-time","4","--noproxy","","--proxy",
                      f"socks5h://127.0.0.1:{shared}","--cacert",str(root/"ca.pem"),
                      "https://connectivitycheck.gstatic.com/primary")
        assert traffic.returncode == 0 and a.receipts[-1][1] == "/primary"
        pending.send_signal(signal.SIGINT)
        assert pending.wait(timeout=8) == 130
    finally:
        b.release.set()
        if pending.poll() is None:
            pending.kill()
            pending.wait()
    assert status()["name"] == "office" and status()["generation"] == initial["generation"]
    # Escape cancels only the check owned by this TUI.
    b.received.clear()
    b.release.clear()
    tui = terminal([])
    tui.expect(b"[active]")
    tui.send(b"/home\rp")
    assert b.received.wait(timeout=8)
    tui.send(b"\x1b")
    tui.expect(b"ancel")
    deadline = time.monotonic() + 5
    while status().get("verification", {}).get("completed_at_ms") is None:
        assert time.monotonic() < deadline
        time.sleep(.05)
    b.release.set()
    assert status()["generation"] == initial["generation"]
    tui.send(b"q")
    assert tui.child.wait(timeout=5) == 0

    # Changing pinned bytes creates a revision. The running endpoint survives the save.
    office = root/"office.json"
    office.write_text(office.read_text()+"\n")
    edit(doc)
    assert status()["generation"] == initial["generation"]
    assert cli("up","office").returncode == 0 and status()["generation"] != initial["generation"]
    result_master, result_slave = pty.openpty()
    stack.callback(os.close, result_master)
    stack.callback(os.close, result_slave)
    fcntl.ioctl(result_slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
    picker = terminal(["up"], stdout=result_slave)
    picker.expect(b"[active]")
    picker.send(b"/home\r")
    assert status()["name"] == "office"
    picker.send(b"\r")
    assert picker.child.wait(timeout=8) == 0 and status()["name"] == "home"
    assert select.select([result_master], [], [], 2)[0]
    assert os.read(result_master, 8192).decode().strip() == f"Connected to home at {status()['endpoint']}"
    assert b"Connected to home at" not in picker.buffer
    b.received.clear()
    b.release.clear()
    ping = subprocess.Popen([binary, "ping", "home"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        assert b.received.wait(timeout=8)
        ping.terminate()
        assert ping.wait(timeout=8) == 143 and status()["name"] == "home"
    finally:
        b.release.set()
        if ping.poll() is None:
            ping.kill()
            ping.wait()
    b.received.clear()
    b.release.clear()
    pending = subprocess.Popen([binary,"ping","home"],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        assert b.received.wait(timeout=8)
        stopping = terminal([])
        stopping.expect(b"[active]")
        stopping.send(b"d")
        stopping.expect(b"Disconnected")
        stopping.send(b"q")
        assert stopping.child.wait(timeout=5) == 0
        assert pending.wait(timeout=8) != 0
    finally:
        b.release.set()
        if pending.poll() is None:
            pending.kill()
            pending.wait()
    assert status()["phase"] == "disconnected"
    with socket.socket() as occupied:
        occupied.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
        occupied.bind(("127.0.0.1",shared))
        occupied.listen()
        assert cli("up","home").returncode == 1
    # The origin still responds directly when only the selected peer is gone.
    b.peer_process.terminate()
    b.peer_process.wait(timeout=5)
    direct = run("curl", "-fsSI", "--max-time", "4", "--noproxy", "*",
                 "--resolve", f"connectivitycheck.gstatic.com:{b.server_port}:127.0.0.1",
                 "--cacert", str(root/"ca.pem"), f"https://connectivitycheck.gstatic.com:{b.server_port}/direct")
    assert direct.returncode == 0 and b.receipts[-1][1] == "/direct"
    count = len(b.receipts)
    assert cli("ping", "home").returncode == 1 and len(b.receipts) == count
    daemon.terminate()
    assert daemon.wait(timeout=8) == 0
    edit("")
    logs = cli("logs","home")
    assert logs.returncode == 0 and "Cleanup complete" in logs.stdout and "listener" in logs.stdout
    assert not list(root.glob("moth-config-*.json")) and not (root/"run/control.sock").exists()


@contextlib.contextmanager
def process_with_env(binary, env):
    proc = subprocess.Popen([binary,"__daemon"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE)
    try:
        deadline = time.monotonic()+5
        while not (Path(env["MOTH_RUNTIME_DIR"])/"control.sock").exists():
            assert time.monotonic()<deadline and proc.poll() is None
            time.sleep(.02)
        yield proc
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=8)


def pending_connections(root, stack):
    """Hold Xray preflight so another client can observe and cancel each transition."""
    binary = sys.argv[1]
    (root / "xray").symlink_to(Path(__file__).with_name("xray.py").resolve())
    (root / "mode").write_text("paused")
    source = root / "office.json"
    source.write_text(json.dumps({
        "inbounds": [{"protocol": "socks", "listen": "127.0.0.1", "port": port()}],
        "outbounds": [{"protocol": "trojan", "settings": {"address": "localhost", "port": 443, "password": "fixture"}}],
    }))
    source.chmod(0o600)
    editor = root / "write.py"
    content = "".join(f"[profiles.{name}]\nfile={json.dumps(str(source))}\n" for name in ("home", "office"))
    editor.write_text(f"from pathlib import Path\nimport sys\nPath(sys.argv[1]).write_text({content!r})\n")
    env = dict(os.environ, PATH=str(root), TMPDIR=str(root), MOTH_CATALOG_DIR=str(root/"data"),
               MOTH_RUNTIME_DIR=str(root/"run"), TERM="xterm", VISUAL=shlex.join([sys.executable, str(editor)]))
    edit = Terminal(binary, ["edit"], env)
    stack.callback(edit.close)
    assert edit.child.wait(timeout=5) == 0
    stack.enter_context(process_with_env(binary, env))
    assert run(binary, "daemon", "down", env=env).returncode == 0
    assert not (root/"run/control.sock").exists()
    stack.callback(run, binary, "daemon", "down", env=env)
    (root/"mode").write_text("ready")
    picker = Terminal(binary, ["up"], env)
    stack.callback(picker.close)
    picker.expect(b"> home")
    picker.send(b"\r")
    assert picker.child.wait(timeout=8) == 0
    assert json.loads(run(binary, "status", "--json", env=env).stdout)["name"] == "home"
    assert run(binary, "down", env=env).returncode == 0
    (root/"mode").write_text("paused")
    dashboard = Terminal(binary, [], env)
    stack.callback(dashboard.close)
    dashboard.expect(b"> home")
    for switching in (False, True):
        if switching:
            (root/"mode").write_text("ready")
            assert run(binary, "up", "office", env=env).returncode == 0
            dashboard.expect(b"Connected to office")
            dashboard.expect(b"[active]")
            (root/"mode").write_text("paused")
        dashboard.send(b"\r")
        deadline = time.monotonic() + 4
        while not (root/"validating").exists():
            assert time.monotonic() < deadline
            time.sleep(.02)
        dashboard.expect(b"Switching to home" if switching else b"Connecting to home")
        dashboard.send(b"d")
        dashboard.expect(b"Disconnected")
        state = json.loads(run(binary, "status", "--json", env=env).stdout)
        assert state["phase"] == "disconnected" and not state["outstanding"]
        assert not list(root.glob("moth-config-*.json"))
        (root/"validating").unlink()
    dashboard.send(b"q")
    assert dashboard.child.wait(timeout=5) == 0


def inline_selection(root, stack):
    binary = sys.argv[1]
    editor = root / "edit.py"
    editor.write_text("import os,pathlib,sys\npathlib.Path(sys.argv[1]).write_text(os.environ['DOC'])\n")
    env = dict(os.environ, MOTH_RUNTIME_DIR=str(root / "run"), MOTH_CATALOG_DIR=str(root / "data"),
               TERM="xterm", VISUAL=shlex.join([sys.executable, str(editor)]))
    def open_term(args, **extra):
        term = Terminal(binary, args, dict(env, **extra), b"shell sentinel\nmoth up\n")
        stack.callback(term.close)
        return term

    def save(doc):
        assert open_term(["edit"], DOC=doc).child.wait(timeout=5) == 0

    home = "[profiles.home]\nurl='trojan://fixture@localhost:443'\n"
    office = home.replace("home", "office")
    save(home)
    term = open_term(["up"])
    term.expect(b"home")
    assert b"\x1b[?1049h" not in term.buffer and b"\x1b[2J" not in term.buffer, "picker cleared shell output"
    assert "shell sentinel" in screen(term.buffer)
    term.send(b"\x1b")
    assert term.child.wait(timeout=5) == 130
    assert not (root/"run/control.sock").exists()
    for action in ("edit", "remove", "replace"):
        save(home + office)
        term = open_term(["up"])
        term.expect(b"> home")
        if action == "edit":
            save(home.replace(":443", ":444") + office)
        else:
            save(office)
            if action == "replace":
                save(home + office)
        term.send(b"\r")
        term.expect(b"Profile changed")
        term.send(b"\x03")
        assert term.child.wait(timeout=5) == 130

    term = open_term(["up"])
    term.expect(b"> home")
    term.send(b"\x1b[B")
    term.expect(b"> office")
    term.send(b"/zzz\r\r")
    term.expect(b"No matching profiles")
    term.resize(8, 25)
    term.send(b"/\x7f\x7f\x7f")
    term.expect(b"> home")
    term.child.send_signal(signal.SIGINT)
    assert term.child.wait(timeout=5) == 130
    # A lost prompt output must unwind raw mode before reporting the error.
    master, slave = pty.openpty()
    stack.callback(os.close, slave)
    control = open_term(["edit"], DOC=home)
    assert control.child.wait(timeout=5) == 0
    with subprocess.Popen([binary, "up"], env=env, stdin=control.slave, stdout=control.slave,
                          stderr=slave) as child:
        try:
            assert select.select([master], [], [], 3)[0]
            os.read(master, 8192)
        finally:
            os.close(master)
        control.send(b"/")
        assert child.wait(timeout=5) == 1
    assert termios.tcgetattr(control.slave) == control.original
    for stream in ("stdin", "stdout", "stderr"):
        streams = dict(stdin=control.slave, stdout=control.slave, stderr=control.slave)
        streams[stream] = subprocess.DEVNULL
        result = subprocess.run([binary, "up"], env=env, timeout=3, **streams)
        assert result.returncode == 2
    save("")
    term = open_term(["up"])
    term.expect(b"moth edit")
    assert term.child.wait(timeout=5) == 1
    assert not (root / "run/control.sock").exists()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory, contextlib.ExitStack() as stack:
        if "--inline" in sys.argv:
            inline_selection(Path(directory), stack)
        elif "--pending" in sys.argv:
            pending_connections(Path(directory), stack)
        else:
            workflow(Path(directory), stack)
