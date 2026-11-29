"""Exercise the actual terminal editor entry point with synthetic profiles."""
import os
import pathlib
import pty
import subprocess
import sys
import tempfile

binary = sys.argv[1]
with tempfile.TemporaryDirectory() as root:
    directory = pathlib.Path(root)
    editor = directory / "fake editor.py"
    editor.write_text("""import os, pathlib, sys
p = pathlib.Path(sys.argv[1])
assert (p.stat().st_mode & 0o777) == 0o600
assert (p.parent.stat().st_mode & 0o777) == 0o700
assert os.environ['EXPECT'] in p.read_text() or 'bad =' in p.read_text()
attempt = pathlib.Path(os.environ['ATTEMPT'])
if os.environ.get('RETRY') == '1' and not attempt.exists():
    attempt.touch()
    p.write_text('bad = "fixture-password"')
else:
    p.write_text(os.environ['NEW'])
sys.exit(int(os.environ['FAIL']))
""")
    store = directory / "moth"
    env = dict(os.environ, MOTH_CATALOG_DIR=str(store), TERM="xterm",
               VISUAL=f'"{sys.executable}" "{editor}"', EDITOR="/usr/bin/false")

    def edit(expect, new, fail=0, retry=False):
        master, slave = pty.openpty()
        try:
            process = subprocess.Popen([binary, "edit"], stdin=slave, stdout=slave,
                                       stderr=subprocess.PIPE,
                                       env=dict(env, EXPECT=expect, NEW=new, FAIL=str(fail), ATTEMPT=str(directory / "attempt"), RETRY=str(int(retry))))
            if retry:
                os.write(master, b"y\n")
            _, errors = process.communicate(timeout=10)
            assert b"fixture-password" not in errors
            return process.returncode
        finally:
            os.close(master)
            os.close(slave)

    doc = "[profiles.office]\nurl='trojan://fixture-password@example.invalid:443'\n"
    assert edit("#", doc) == 0
    assert edit("profiles.office", doc.replace("office", "home")) == 0
    assert edit("profiles.home", "", 1) == 1
    assert edit("profiles.home", doc.replace("office", "home").replace(":443", ":444"), retry=True) == 0
    assert edit(":444", "") == 0
