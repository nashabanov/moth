"""Verify generation-scoped dashboard identity with a local synthetic engine."""

import contextlib
import json
import os
import pty
import select
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import uuid

from dashboard_workflow import dashboard, until


@contextlib.contextmanager
def picker(binary, env, *args):
    master, slave = pty.openpty()
    try:
        with subprocess.Popen(
            [binary, *args], env=env, stdin=slave, stdout=slave, stderr=slave
        ) as child:
            try:
                stream = bytearray()

                def read():
                    if select.select([master], [], [], 0.1)[0]:
                        stream.extend(os.read(master, 16384))
                    return stream.decode()

                def answer(text):
                    os.write(master, f"{text}\n".encode())

                def expect(text):
                    return until(read, lambda output: text in output)

                yield child, expect, answer
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(3)
    finally:
        os.close(master)
        os.close(slave)


def verify(root, binary):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        listener = probe.getsockname()[1]
    (root / "xray").symlink_to(Path(__file__).with_name("xray.py").resolve())
    (root / "mode").write_text("ready")
    config = root / "trojan.json"
    config.write_text(json.dumps({
        "inbounds": [{"protocol": "socks", "listen": "127.0.0.1", "port": listener}],
        "outbounds": [{
            "protocol": "trojan",
            "settings": {"address": "peer.invalid", "port": 443, "password": "fixture-secret"},
            "streamSettings": {"network": "raw", "security": "tls"},
        }],
    }))
    env = dict(
        os.environ,
        MOTH_CATALOG_DIR=str(root / "catalog"),
        MOTH_RUNTIME_DIR=str(root / "run"),
        TMPDIR=str(root),
        PATH=str(root),
    )

    def cli(*args, input=None):
        return subprocess.run(
            [binary, *args], env=env, check=True, capture_output=True, text=True,
            timeout=12, input=input,
        ).stdout.strip()

    with picker(binary, env, "up", "--pick") as (child, expect, _):
        expect("No saved profiles. Use moth profile add or moth profile import.")
        assert child.wait(3) == 0
        assert not (root / "run/control.sock").exists()

    with contextlib.ExitStack() as stack:
        daemon = stack.enter_context(subprocess.Popen([binary, "__daemon"], env=env))

        def stop():
            daemon.terminate()
            try:
                assert daemon.wait(10) == 0
            except subprocess.TimeoutExpired:
                daemon.kill()
                daemon.wait(3)
                raise

        stack.callback(stop)
        until(lambda: (root / "run/control.sock").exists(), bool)
        trojan = cli("profile", "add", "--config", str(config), "--name", "JSON profile")
        with picker(binary, env, "up", "--pick") as (child, expect, answer):
            output = expect("Select a profile by number")
            assert f"1. JSON profile  manual  {trojan}" in output
            assert "fixture-secret" not in output
            answer(1)
            assert child.wait(12) == 0
        status = json.loads(cli("observe", "--json"))
        with picker(binary, env, "profile", "remove", "--pick") as (child, expect, answer):
            expect("Select a profile by number")
            answer(1)
            expect(f"Remove JSON profile ({trojan})? [y/N]")
            answer("")
            assert child.wait(3) == 0
        assert trojan in cli("profile", "list")

        with dashboard(binary, env, expected=(f"> JSON profile  {trojan}",), inspect=True) as (keypress, read):
            keypress(b"x")
            until(read, lambda output: f"Remove JSON profile ({trojan})?" in output)
            keypress(b"\r")
            until(read, lambda output: f"Remove JSON profile ({trojan})?" not in output)
            assert trojan in cli("profile", "list")
            keypress(b"x")
            until(read, lambda output: f"Remove JSON profile ({trojan})?" in output)
            keypress(b"y")
            until(read, lambda output: "Profile removed." in output)
            assert trojan not in cli("profile", "list")
        observed = json.loads(cli("observe", "--json"))
        assert observed["generation"] == status["generation"]
        assert observed["phase"] == "connected"
        assert status["profile"]["id"] == trojan
        identity = status["identity"]
        assert identity == {
            "source": "json",
            "outbound": {"protocol": "trojan", "transport": "raw", "security": "tls"},
        }, identity

        for name in ("First link", "Second link"):
            cli(
                "profile", "import", "--stdin", "--name", name,
                input=f"vless://{uuid.uuid4()}@share.invalid:443?type=tcp&security=tls",
            )
        origin = f"https://127.0.0.1:{listener}"
        check_args = [binary, "check", "--origin", origin]
        human = subprocess.run(check_args, env=env, capture_output=True, text=True, timeout=12)
        assert human.returncode == 1
        assert "Last check       Connection failed" in human.stdout
        assert "Local proxy      Ready · SOCKS5" in human.stdout
        assert origin not in human.stdout and origin not in human.stderr
        assert "Destination check failed" in human.stderr
        check = subprocess.run(
            [*check_args, "--json"], env=env, capture_output=True, text=True, timeout=12,
        )
        assert check.returncode == 1
        assert "Destination check failed" in check.stderr and origin not in check.stderr
        assert origin not in check.stdout and json.loads(check.stdout)["version"] == 3
        failure = json.loads(check.stdout)["observations"]["check"]
        expected = (
            "Local inbound: SOCKS5", "Outbound: Trojan", "Transport: RAW",
            "Security: TLS", "Input: JSON", "Session:", "Local ready:",
            f"Check: {failure['outcome'].title()} at {failure['observed_at_unix_ms']}",
            "ms ago", "Destination check failed", "First link", "Second link",
        )
        with dashboard(
            binary, env, expected=expected,
            private=("fixture-secret", "peer.invalid", "share.invalid"), inspect=True,
        ) as (keypress, read):
            before = read()
            initial = next(name for name in ("First link", "Second link") if f"> {name}" in before)
            next_name = "Second link" if initial == "First link" else "First link"
            keypress(b"\x1b[B")
            after = until(read, lambda screen: f"> {next_name}" in screen)
            assert all(text in after for text in expected)
            assert "Outbound: VLESS" not in after

        assert json.loads(cli("observe", "--json"))["generation"] == status["generation"]
        duplicate = [
            cli("profile", "add", "--config", str(config), "--name", "Duplicate")
            for _ in range(2)
        ]
        listed_ids = [line.split()[0] for line in cli("profile", "list").splitlines()]
        selected = duplicate[1]
        with picker(binary, env, "switch", "--pick") as (child, expect, answer):
            output = expect("Select a profile by number")
            for identifier in duplicate:
                assert f"{listed_ids.index(identifier) + 1}. Duplicate  manual  {identifier}" in output
            answer(listed_ids.index(selected) + 1)
            assert child.wait(12) == 0
        switched = json.loads(cli("observe", "--json"))
        assert switched["profile"]["id"] == selected
        assert switched["generation"] > status["generation"]

        stale = duplicate[0]
        with picker(binary, env, "profile", "remove", "--pick") as (child, expect, answer):
            expect("Select a profile by number")
            answer(listed_ids.index(stale) + 1)
            expect(f"Remove Duplicate ({stale})? [y/N]")
            cli("profile", "remove", stale)
            answer("y")
            expect("Selected profile is missing. Run --pick again.")
            assert child.wait(3) == 1
        assert selected in cli("profile", "list")

        remaining = [line.split()[0] for line in cli("profile", "list").splitlines()]
        with picker(binary, env, "profile", "remove", "--pick") as (child, expect, answer):
            expect("Select a profile by number")
            answer(remaining.index(selected) + 1)
            expect(f"Remove Duplicate ({selected})? [y/N]")
            answer("y")
            assert child.wait(3) == 0
        assert selected not in cli("profile", "list")
        assert json.loads(cli("observe", "--json"))["generation"] == switched["generation"]

        check = subprocess.run(
            [binary, "check", "--origin", f"https://127.0.0.1:{listener}", "--json"],
            env=env, capture_output=True, text=True, timeout=12,
        )
        assert check.returncode == 1
        settings = root / "catalog" / "settings.toml"
        settings.write_text('[session]\nfields = ["protocol", "traffic"]\n[keys]\nstop = "s"\nremove = "r"\n')
        with dashboard(
            binary, env,
            expected=("Outbound: Trojan", "Traffic:", "Session:", "Destination check failed", "s Stop", "r Remove"),
            private=("fixture-secret",), inspect=True,
        ) as (keypress, read):
            before = read()
            assert all(label not in before for label in (
                "Local inbound:", "Input:", "Transport:", "Security:", "Check progress:", "d Stop",
            ))
            keypress(b"r")
            until(read, lambda screen: "y Confirm" in screen)
            keypress(b"y")
            until(lambda: cli("profile", "list").splitlines(), lambda rows: len(rows) == 1)
            until(read, lambda screen: "Action pending" not in screen and "y Confirm" not in screen)
            keypress(b"s")
            until(read, lambda screen: "Session: Disconnected" in screen)
            assert json.loads(cli("observe", "--json"))["phase"] == "disconnected"

    assert not (root / "run/control.sock").exists()
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("127.0.0.1", listener))


with tempfile.TemporaryDirectory() as directory:
    verify(Path(directory), sys.argv[1])
