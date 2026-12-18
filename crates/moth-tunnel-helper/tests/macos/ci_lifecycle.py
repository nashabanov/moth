"""Public CLI and independent process/kernel observations on a disposable Mac."""
import json
import os
import pathlib
import pty
import signal
import socket
import subprocess
import sys
import tempfile
import time

CLI = pathlib.Path(sys.argv[1]).resolve()
XRAY = pathlib.Path(sys.argv[2]).resolve()
SERVICE = "system/org.moth.tunnel"


def wait(check, timeout=20):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if result := check():
            return result
        time.sleep(0.05)
    raise RuntimeError(f"observation timed out: {check.__name__}")


def interfaces():
    return set(subprocess.check_output(["/sbin/ifconfig", "-l"]).split())


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def trial(root, case):
    env = dict(os.environ, MOTH_RUNTIME_DIR=str(root / "run"),
               MOTH_CATALOG_DIR=str(root / "catalog"), TERM="xterm")
    editor = root / "editor"
    editor.write_text("#!/bin/sh\nprintf \"[profiles.lab]\\nurl='trojan://synthetic@127.0.0.1:443'\\n\" > \"$1\"\n")
    editor.chmod(0o700)
    env["VISUAL"] = str(editor)
    master, slave = pty.openpty()
    try:
        subprocess.run([CLI, "edit"], env=env, stdin=slave, stdout=slave,
                       stderr=subprocess.PIPE, check=True, timeout=5)
    finally:
        os.close(slave)
        os.close(master)
    packet_pid = root / "packet.pid"
    draining = root / "draining"
    interrupt = case in ("interrupt", "interrupt-shutdown")
    engine = root / "xray"
    if case == "pinned":
        engine.symlink_to(XRAY)
    else:
        engine.write_text(f"""#!{sys.executable}
import os, pathlib, signal, sys, time
if sys.argv[1] == "version" or "-test" in sys.argv:
    os.execv({str(XRAY)!r}, [{str(XRAY)!r}, *sys.argv[1:]])
assert os.environ["XRAY_TUN_FD"] == "0"
os.fstat(0)
if {interrupt!r}:
    signal.signal(signal.SIGTERM, lambda *_: pathlib.Path({str(draining)!r}).touch())
pathlib.Path({str(packet_pid)!r}).write_text(str(os.getpid()))
time.sleep(60)
""")
        engine.chmod(0o700)
    env["PATH"] = str(root) + ":" + env["PATH"]
    before = interfaces()
    daemon = subprocess.Popen([CLI, "__daemon"], env=env)
    start = None
    try:
        def status():
            result = subprocess.run([CLI, "status", "--json"], env=env,
                                    capture_output=True, timeout=4)
            return json.loads(result.stdout) if result.returncode == 0 else None
        wait(status)
        start = subprocess.Popen([CLI, "tunnel", "up", "lab"], env=env,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if case != "pinned":
            wait(lambda: packet_pid.exists() and packet_pid.read_text())
            pid = int(packet_pid.read_text())
            assert interfaces() - before, "missing acquired interface"
            assert status()["tunnel"]
            if case == "down":
                subprocess.run([CLI, "tunnel", "down"], env=env, check=True, timeout=15)
            elif interrupt:
                start.send_signal(signal.SIGINT)
                assert start.wait(timeout=4) == 130
                assert status()["tunnel"] and alive(pid)
                # Observe TERM in the gated engine before interrupting the waiter.
                scope = "daemon" if case == "interrupt-shutdown" else "tunnel"
                stop = [CLI, scope, "down"]
                with subprocess.Popen(stop, env=env) as first:
                    wait(draining.exists, 4)
                    assert status()["phase"] == "disconnecting" and alive(pid)
                    first.send_signal(signal.SIGINT)
                    assert first.wait(timeout=4) == 130
                    subprocess.run(stop, env=env, check=True, timeout=15)
                if scope == "daemon":
                    assert daemon.wait(timeout=10) == 0
                    assert not (root / "run/control.sock").exists()
                else:
                    assert status()["phase"] != "connected"
            elif case == "uninstall":
                subprocess.run([CLI, "tunnel", "uninstall"], env=env, check=True, timeout=30)
            elif case == "daemon-exit":
                daemon.kill()
                daemon.wait(timeout=5)
            elif case == "helper-exit":
                subprocess.run(["sudo", "-n", "/bin/launchctl", "kill", "SIGKILL", SERVICE],
                               check=True, timeout=5)
            else:
                os.kill(pid, signal.SIGKILL)
            wait(lambda: not alive(pid))
        _, errors = start.communicate(timeout=35)
        assert start.returncode == (130 if interrupt else 1), (case, start.returncode)
        if case == "pinned":
            assert b"reach the profile resolver through the selected server" in errors, errors.decode()
        wait(lambda: interfaces() == before)
        if case == "daemon-exit":
            engine.unlink()
            engine.symlink_to(XRAY)
            daemon = subprocess.Popen([CLI, "__daemon"], env=env)
            wait(status)
            retry = subprocess.run([CLI, "tunnel", "up", "lab"], env=env,
                                   capture_output=True, timeout=30)
            assert retry.returncode == 1 and b"reach the profile resolver through the selected server" in retry.stderr
            wait(lambda: interfaces() == before)
        if daemon.poll() is None:
            wait(lambda: (s := status()) and not s.get("tunnel") and not s["outstanding"])
        if case == "uninstall":
            subprocess.run([CLI, "tunnel", "setup"], env=env, check=True, timeout=30)
        print(f"{case}: outcome observed, packet ownership drained, interfaces restored", flush=True)
    finally:
        if daemon.poll() is None:
            daemon.terminate()
            daemon.wait(timeout=20)
        if start is not None and start.poll() is None:
            start.kill()
            start.wait(timeout=5)


def check_denial():
    path = "/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock"
    baseline = interfaces()
    with socket.socket(socket.AF_UNIX) as channel:
        channel.settimeout(4)
        channel.connect(path)
        channel.sendall(b"FMTH0")
        assert channel.recv(1) == b""
    probe = """import socket, sys
s = socket.socket(socket.AF_UNIX)
s.settimeout(4)
s.connect(sys.argv[1])
try:
    s.sendall(b'V')
    assert s.recv(4) == b''
except (ConnectionResetError, BrokenPipeError):
    pass
"""
    subprocess.run(["sudo", "-n", "-u", "nobody", "/usr/bin/python3", "-I", "-S", "-c", probe, path],
                   cwd="/", check=True, timeout=10)
    assert interfaces() == baseline
    print("Different UID and incompatible request denied before acquisition", flush=True)


check_denial()
for scenario in ["pinned", "down", "interrupt", "interrupt-shutdown", "engine-exit", "daemon-exit", "helper-exit", "uninstall"]:
    with tempfile.TemporaryDirectory(prefix="moth-life-", dir="/private/tmp") as tmp:
        trial(pathlib.Path(tmp), scenario)
