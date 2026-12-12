"""Run the native accessory against two private loopback peers on macOS."""
import contextlib
import json
import os
from pathlib import Path
import select
import shlex
import socket
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "fixtures"))
from terminal import trial
from verification_workflow import Terminal, credentials, peer, port, run


def exercise(root, stack):
    binary, native = sys.argv[1:]
    fake = root / "reply"
    fake.write_text("""#!/bin/sh
set -eu
read -r first
echo '{"version":1,"state":"Connected","rows":[],"disconnect":true,"selectable":true,"busy":false}'
read -r second
case "$second" in *down*) ;; *) exit 1 ;; esac
echo '{"version":1,"state":"Disconnected","rows":[],"disconnect":false,"selectable":true,"busy":false}'
if read -r extra; then exit 1; fi
touch "$0.closed"
""")
    fake.chmod(0o700)
    subprocess.run([native, fake, "queue"], check=True, timeout=8)
    assert (root / "reply.closed").exists()
    credentials(root)
    shared = port()
    names = ("office", "home")
    office, home = [peer(root, name, stack, shared) for name in names]
    editor = root / "editor.py"
    editor.write_text("import os,pathlib,sys\npathlib.Path(sys.argv[1]).write_text(os.environ['DOC'])\n")
    env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"), TERM="xterm",
               MOTH_RUNTIME_DIR=str(root / "run"), SSL_CERT_FILE=str(root / "ca.pem"),
               TMPDIR=str(root), VISUAL=shlex.join([sys.executable, str(editor)]))
    doc = "".join(f"[profiles.{n}]\nfile={json.dumps(str(root / (n + '.json')))}\n" for n in names)
    edit = Terminal(binary, ["edit"], dict(env, DOC=doc))
    stack.callback(edit.close)
    assert edit.child.wait(timeout=8) == 0

    def cli(*args):
        result = run(binary, *args, env=env, text=True)
        assert result.returncode == 0, args
        return result.stdout

    def status():
        return json.loads(cli("status", "--json"))

    def launch(mode):
        launch_env = dict(env, PATH="/usr/bin:/bin:/usr/sbin:/sbin") if mode == "activate" else env
        child = subprocess.Popen([native, binary, mode], env=launch_env, stdout=subprocess.PIPE)
        stack.callback(lambda: child.poll() is None and (child.kill() or child.wait(timeout=3)))
        return child

    def expect(child, label):
        assert select.select([child.stdout], [], [], 10)[0] and child.stdout.readline().strip() == label

    stack.callback(lambda: run(binary, "daemon", "down", env=env))
    first = launch("observe")
    expect(first, b"ready")
    assert not (root / "run/control.sock").exists()
    cli("up", "office")
    expect(first, b"office")
    dashboard = Terminal(binary, [], env)
    stack.callback(dashboard.close)
    dashboard.expect(b"Connected to office")
    dashboard.send(b"/home\r")
    time.sleep(.2)
    dashboard.send(b"\r")
    dashboard.expect(b"Connected to home")
    before = status()
    assert before["name"] == "home"
    cli("ping", "home")
    assert first.wait(timeout=10) == 0
    assert status()["generation"] == before["generation"]
    assert len(home.receipts) == 1 and not office.receipts
    if os.environ.get("MOTH_TEST_TERMINAL") == "1":
        trial(binary, native, root)
        assert status()["generation"] == before["generation"]
    cli("ping", "home")
    assert len(home.receipts) == 2
    cli("up", "office")
    dashboard.expect(b"Connected to office")
    assert status()["generation"] != before["generation"]
    assert launch("disconnect").wait(timeout=12) == 0
    dashboard.expect(b"Disconnected")
    dashboard.send(b"q")
    assert dashboard.child.wait(timeout=5) == 0
    final = status()
    assert final["phase"] == "disconnected" and not final["outstanding"]
    assert len(home.receipts) == 2 and not office.receipts
    with socket.socket() as check:
        assert check.connect_ex(("127.0.0.1", shared)) != 0
    cli("daemon", "down")
    assert not (root / "run/control.sock").exists()
    if os.environ.get("MOTH_TEST_HOMEBREW") == "1":
        assert launch("activate").wait(timeout=20) == 0
        assert status()["name"] == "office"
        cli("ping", "office")
        assert len(office.receipts) == 1
        cli("daemon", "down")
        assert not (root / "run/control.sock").exists()
        with socket.socket() as check:
            assert check.connect_ex(("127.0.0.1", shared)) != 0


with tempfile.TemporaryDirectory() as directory, contextlib.ExitStack() as stack:
    exercise(Path(directory), stack)
