"""Opt-in Terminal.app trial with a private catalog and an interactive dashboard."""
import os
from pathlib import Path
import shlex
import subprocess
import sys
import termios
import time


def dashboard(binary, root):
    os.environ.update(MOTH_CATALOG_DIR=str(root / "catalog"), MOTH_RUNTIME_DIR=str(root / "run"))
    assert os.isatty(0) and os.isatty(1)
    original = termios.tcgetattr(0)
    child = subprocess.Popen([binary])
    try:
        until = time.monotonic() + 5
        while termios.tcgetattr(0) == original or not (root / "catalog").exists():
            assert child.poll() is None and time.monotonic() < until
            time.sleep(.05)
        time.sleep(.5)
        child.terminate()
        assert child.wait(timeout=4) == 0
        assert termios.tcgetattr(0) == original
        (root / "done").touch()
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()


def trial(binary, launcher, root):
    executable = root / "Moth's $(false) test"
    args = [sys.executable, str(Path(__file__).resolve()), "--dashboard", binary, str(root)]
    executable.write_text("#!/bin/sh\nexec " + shlex.join(args) + "\n")
    executable.chmod(0o700)
    subprocess.run([launcher, executable], check=True, timeout=16)
    deadline = time.monotonic() + 12
    while not (root / "done").exists():
        assert time.monotonic() < deadline
        time.sleep(.1)


if __name__ == "__main__":
    assert sys.argv[1] == "--dashboard"
    dashboard(sys.argv[2], Path(sys.argv[3]))
