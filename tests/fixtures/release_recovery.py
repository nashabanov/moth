"""Opt-in, unprivileged macOS release trial with two Xray peers and a private daemon."""
import contextlib
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from verification_workflow import Terminal, credentials, peer, port, process, process_with_env, run, wait_port


def children(pid):
    result = run("pgrep", "-P", str(pid))
    assert result.returncode in (0, 1)
    return result.stdout.split()


def drained(root, listener):
    assert not list(root.glob("moth-config-*.json"))
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("127.0.0.1", listener))


def trial(binary, root, stack, protocol):
    credentials(root)
    listener = port()
    names = ("office", "home")
    peers = {name: peer(root, name, stack, listener) for name in names}
    editor = root / "editor.py"
    editor.write_text("import os,pathlib,sys\npathlib.Path(sys.argv[1]).write_text(os.environ['DOC'])\n")
    doc = ""
    for name in names:
        path = root / (name + ".json")
        data = json.loads(path.read_text())
        data["inbounds"][0]["protocol"] = protocol
        path.write_text(json.dumps(data))
        doc += f"[profiles.{name}]\nfile={json.dumps(str(path))}\n"
    runtime = root / "run"
    env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"), TERM="xterm",
               MOTH_RUNTIME_DIR=str(runtime), TMPDIR=str(root), SSL_CERT_FILE=str(root / "ca.pem"),
               VISUAL=shlex.join([sys.executable, str(editor)]), DOC=doc)
    if os.environ.get("MOTH_TEST_KEG_ONLY") == "1":
        # Keep the qualified peer on the harness PATH only.
        override = root / "bin"
        override.mkdir()
        env["PATH"] = str(override) + ":/usr/bin:/bin:/usr/sbin:/sbin"
        assert not shutil.which("xray", path=env["PATH"])
    edit = Terminal(binary, ["edit"], env)
    stack.callback(edit.close)
    assert edit.child.wait(timeout=8) == 0

    def cli(*args, code=0):
        result = run(binary, *args, env=env)
        assert result.returncode == code, (args[0], result.returncode)
        return result.stdout

    def state():
        return json.loads(cli("status", "--json"))

    def verify(name):
        before = len(peers[name].receipts)
        cli("ping", name)
        assert len(peers[name].receipts) == before + 1
        assert not list(root.glob("moth-config-*.json")), "ready proxy retained its config"

    daemon = stack.enter_context(process_with_env(binary, env))
    counts = []
    for _ in range(3):
        last = None
        for name in ("office", "home", "home", "office"):
            cli("up", name)
            current = state()
            assert current["name"] == name and current["phase"] == "connected"
            if last:
                assert (current["generation"] == last["generation"]) == (name == last["name"])
            verify(name)
            last = current
        cli("down")
        assert not state()["outstanding"] and not children(daemon.pid)
        drained(root, listener)
        files = run("lsof", "-nP", "-p", str(daemon.pid), "-Ff")
        assert files.returncode == 0
        counts.append(sum(line[1:].isdigit() for line in files.stdout.splitlines() if line.startswith(b"f")))

    cli("up", "office")
    generation = state()["generation"]
    origin = peers["office"]
    verify("office")
    if os.environ.get("MOTH_TEST_KEG_ONLY") == "1":
        # A newly installed PATH engine takes precedence only on the next launch.
        candidate = override / "xray"
        candidate.write_text("#!/bin/sh\necho Xray 0.0.0\n")
        candidate.chmod(0o700)
        cli("up", "home", code=1)
        assert state()["generation"] == generation and state()["phase"] == "connected"
        verify("office")
        candidate.unlink()
        cli("up", "home")
        verify("home")
        cli("up", "office")
        generation = state()["generation"]
    # Keep the origin reachable while the remote Xray process stops responding.
    origin.peer_process.send_signal(signal.SIGSTOP)
    try:
        before = len(origin.receipts)
        cli("ping", "office", code=1)
        assert len(origin.receipts) == before and state()["generation"] == generation
        host = "connectivitycheck.gstatic.com"
        direct = run("curl", "-fsSI", "--max-time", "4", "--noproxy", "*",
                     "--resolve", f"{host}:{origin.server_port}:127.0.0.1",
                     "--cacert", root / "ca.pem", f"https://{host}:{origin.server_port}/direct")
        assert direct.returncode == 0 and origin.receipts[-1][1] == "/direct"
    finally:
        origin.peer_process.send_signal(signal.SIGCONT)
    origin.peer_process.terminate()
    origin.peer_process.wait(timeout=5)
    before = len(origin.receipts)
    cli("ping", "office", code=1)
    assert len(origin.receipts) == before and state()["phase"] == "connected"
    server = root / "office-server.json"
    restored = stack.enter_context(process("xray", "run", "-config", server))
    wait_port(json.loads(server.read_text())["inbounds"][0]["port"], restored)
    verify("office")
    assert state()["generation"] == generation

    # An old reply must never replace fresh evidence on another generation.
    origin.received.clear()
    origin.reply_attempted.clear()
    origin.release.clear()
    try:
        with process(binary, "ping", "office", env=env) as held:
            assert origin.received.wait(timeout=4)
            cli("up", "home")
            assert held.wait(timeout=5) != 0
            verify("home")
            fresh = state()
            assert fresh["generation"] != generation and fresh["verification"]
    finally:
        origin.release.set()
    assert origin.reply_attempted.wait(timeout=3)
    after = state()
    assert after["verification"] == fresh["verification"] and after["generation"] == fresh["generation"]
    verify("home")
    assert state()["name"] == "home"
    cli("up", "office")
    verify("office")

    # Observe descendants only. Signal the daemon through its original handle.
    worker, = children(daemon.pid)
    engine, = children(int(worker))
    endpoint = runtime / "control.sock"
    original = endpoint.stat().st_ino
    daemon.kill()
    daemon.wait(timeout=5)
    until = time.monotonic() + 6
    while True:
        observed = run("ps", "-p", b",".join((worker, engine)).decode(), "-o", "pid=")
        assert observed.returncode in (0, 1)
        if observed.returncode == 1 and not observed.stdout.strip():
            break
        assert time.monotonic() < until, "owned descendants survived"
        time.sleep(.05)
    drained(root, listener)
    assert not cli("status", "--json", code=1)
    assert endpoint.stat().st_ino == original
    # Exercise explicit recovery in the original runtime without fixture cleanup.
    try:
        cli("up", "office")
        verify("office")
    finally:
        cli("daemon", "down")
    assert not endpoint.exists()
    drained(root, listener)
    with process_with_env(binary, env) as driver:
        cli("up", "office")
        verify("office")
        # Require the full private process tree, exact image and unique listener.
        owner, = children(driver.pid)
        pid, = children(int(owner))
        image = Path(shutil.which("xray")).resolve()
        mapped = run("lsof", "-a", "-p", pid, "-d", "txt", "-Fn", str(image))
        assert mapped.returncode == 0 and b"n" + os.fsencode(image) in mapped.stdout.splitlines()
        listening = run("lsof", "-nP", "-t", f"-iTCP@127.0.0.1:{listener}", "-sTCP:LISTEN")
        assert listening.returncode == 0 and listening.stdout.split() == [pid]
        assert driver.poll() is None and children(driver.pid) == [owner] and children(int(owner)) == [pid]
        os.kill(int(pid), signal.SIGKILL)
        until = time.monotonic() + 6
        while True:
            failed = state()
            if failed["phase"] == "failed" and not failed["outstanding"]:
                break
            assert time.monotonic() < until, "unexpected engine exit did not settle"
            time.sleep(.05)
        assert not children(driver.pid) and run("ps", "-p", pid).returncode == 1
        assert failed["failure"] and failed["ready_at_unix_ms"] is None
        drained(root, listener)
        cli("up", "office")
        verify("office")
        cli("daemon", "down")
    assert not endpoint.exists()
    drained(root, listener)
    print(protocol, "3 drained switch cycles, daemon FD counts", counts,
          "late reply, peer stall/loss/restoration, engine and daemon loss, explicit recovery and teardown passed")


if __name__ == "__main__":
    for kind in ("socks", "http"):
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as cleanup:
            trial(str(Path(sys.argv[1]).resolve()), Path(tmp), cleanup, kind)
