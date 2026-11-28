#!/usr/bin/env python3
"""Opt-in crash research against a locally built Moth binary on macOS."""
import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import platform
import socket
import subprocess
import tempfile
import time

from recovery import assess

STAGES = ("validation", "probe", "connected", "switch", "drain")


def wait_for(predicate, label, timeout=6):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.01)
    raise AssertionError(f"Timed out waiting for {label}")


def identity(path):
    try:
        info = path.lstat()
        return info.st_dev, info.st_ino
    except FileNotFoundError:
        return None


def locked(path):
    try:
        with path.open("rb") as stream:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return True
    except FileNotFoundError:
        pass
    return False


def listening(port):
    with socket.socket() as probe:
        probe.settimeout(0.1)
        return probe.connect_ex(("127.0.0.1", port)) == 0


def free_port():
    with socket.socket() as reserved:
        reserved.bind(("127.0.0.1", 0))
        return reserved.getsockname()[1]


@contextmanager
def owner(binary):
    with tempfile.TemporaryDirectory(prefix="moth-crash-", dir="/private/tmp") as directory:
        lab = Lab(binary, Path(directory))
        try:
            yield lab
        finally:
            lab.cleanup()


class Lab:
    def __init__(self, binary, root):
        self.binary = binary
        self.root = root
        self.runtime = root / "run"
        self.runtime.mkdir(mode=0o700)
        self.endpoint = self.runtime / "control.sock"
        self.lock = self.runtime / "daemon.lock"
        self.env = {
            "MOTH_RUNTIME_DIR": str(self.runtime),
            "MOTH_CATALOG_DIR": str(root / "catalog"),
            "PATH": str(root),
            "TMPDIR": str(root),
        }
        (root / "xray").symlink_to(Path(__file__).resolve().with_name("xray.py"))
        self.processes = []
        self.ports = []

    def config(self):
        port = free_port()
        while port in self.ports:
            port = free_port()
        self.ports.append(port)
        config = self.root / f"{port}.json"
        config.write_text(json.dumps({
            "inbounds": [{"listen": "127.0.0.1", "port": port, "protocol": "socks"}],
            "outbounds": [{"protocol": "trojan", "settings": {"servers": [{
                "address": "127.0.0.1", "port": 443, "password": "fixture-only"
            }]}}],
        }))
        return port, config

    def start(self, *args):
        process = subprocess.Popen(
            [str(self.binary), *args], env=self.env,
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        self.processes.append(process)
        return process

    def daemon(self):
        process = self.start("__daemon")
        wait_for(lambda: identity(self.endpoint), "daemon endpoint")
        assert process.poll() is None, "Daemon exited before accepting requests"
        assert self.result(self.start("status", "--json")) == "disconnected"
        return process

    def result(self, process):
        stdout, stderr = process.communicate(timeout=12)
        assert b"fixture-only" not in stdout + stderr, "Unexpected fixture credential"
        if process.returncode == 0:
            if not stdout:
                return "ok"
            if stdout.startswith(b"{"):
                return json.loads(stdout)["phase"].lower()
            return stdout.split(maxsplit=1)[0].decode().lower()
        for fragment, label in (
            (b"after submission", "outcome-unknown"),
            (b"socket is unreachable", "endpoint-occupied"),
            (b"ProxyPortOccupied", "proxy-port-occupied"),
            (b"endpoint", "unsafe-endpoint"),
            (b"Exited", "child-exited"),
            (b"Validation", "validation-failed"),
            (b"Spawn", "spawn-failed"),
            (b"Readiness", "readiness-failed"),
            (b"Conflict", "conflict"),
            (b"unavailable", "unavailable"),
        ):
            if fragment in stderr:
                return label
        return f"error-{process.returncode}"

    def control(self, port, stage):
        return self.root / f"{port}-{stage}-0"

    def pause(self, port, stage):
        (self.root / f"{port}-pause-{stage}").touch()

    def snapshot_count(self):
        return len(list(self.root.glob("moth-config-*.json")))

    def inventory(self):
        leases = list(self.root.glob("*-*/lease"))
        return {
            "engine": sum(locked(p) for p in leases if "-engine-" in p.parent.name),
            "helper": sum(locked(p) for p in leases if "-validation-" in p.parent.name),
            "listener": sum(listening(p) for p in self.ports),
            "snapshot": self.snapshot_count(),
            "lock-file": identity(self.lock) is not None,
            "lock-held": locked(self.lock),
            "socket": identity(self.endpoint) is not None,
        }

    def cleanup(self):
        (self.root / "stop-all").touch()
        for process in self.processes:
            if process.poll() is None and process.args[-1] == "__daemon":
                process.terminate()
        for process in self.processes:
            try:
                process.communicate(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()
                process.communicate(timeout=3)
        wait_for(
            lambda: all(not locked(p) for p in self.root.glob("*-*/lease")),
            "fixture workers to exit",
        )
        assert all(not listening(p) for p in self.ports), "Fixture listener survived cleanup"


def crash_case(binary, stage, victim, verify_recovery=False):
    with owner(binary) as lab:
        port, config = lab.config()
        daemon = lab.daemon()
        if stage in ("validation", "probe", "drain"):
            lab.pause(port, stage)
        operation = lab.start("up", "--config", str(config))
        worker = lab.control(port, "engine")
        if stage == "validation":
            worker = lab.control(port, "validation")
            wait_for(lambda: (worker / "entered").exists(), "validation")
        elif stage == "probe":
            wait_for(lambda: (worker / "probing").exists(), "readiness challenge")
        else:
            assert lab.result(operation) == "connected"
            operation = None
            if stage == "switch":
                next_port, next_config = lab.config()
                lab.pause(next_port, "validation")
                profile = subprocess.run(
                    [str(binary), "profile", "add", "--name", "next", "--config", str(next_config)],
                    env=lab.env, capture_output=True, timeout=5,
                )
                assert profile.returncode == 0, "Could not add synthetic profile"
                profile_id = profile.stdout.decode().strip()
                operation = lab.start("switch", "--profile", profile_id)
                worker = lab.control(next_port, "validation")
                wait_for(lambda: (worker / "entered").exists(), "switch validation")
            elif stage == "drain":
                operation = lab.start("down")
                wait_for(lambda: (worker / "draining").exists(), "child drain")
        before = lab.inventory()
        if victim == "daemon":
            daemon.kill()
            assert daemon.wait(timeout=3) == -9
        else:
            (worker / "exit").touch()
            wait_for(lambda: not locked(worker / "lease"), "fixture child exit")
        accepted = lab.result(operation) if operation else None
        if victim == "child" and stage == "connected":
            wait_for(
                lambda: lab.result(lab.start("status", "--json")) == "failed",
                "daemon to report exited child",
            )
        residual = lab.inventory()
        for marker in lab.root.glob("*-pause-*"):
            marker.unlink()
        commands = (
            ("status", "--json"), ("down",), ("up", "--config", str(config)),
        )
        if victim == "daemon" and verify_recovery:
            identity_before = identity(lab.endpoint)
            for command in commands:
                client = lab.start(*command)
                stdout, stderr = client.communicate(timeout=6)
                assert client.returncode == 1 and not stdout
                assert stderr == (
                    b"Moth: Daemon control socket is unreachable. Proxy state is unknown. "
                    b"Inspect the runtime endpoint before retrying.\n"
                )
                assert identity(lab.endpoint) == identity_before
                assert lab.inventory() == residual
            status = down = up = "endpoint-occupied"
        else:
            status, down, up = (lab.result(lab.start(*command)) for command in commands)
        if victim == "daemon":
            assert before["socket"] and residual["socket"] and not residual["lock-held"]
            assert status == down == up == "endpoint-occupied"
        elif stage == "switch":
            assert status == "connected" and down == "disconnected" and up == "connected"
        else:
            assert down == "disconnected" and up == "connected"
        return {
            "stage": stage, "victim": victim, "before": before,
            "residual": residual, "accepted": accepted,
            "status": status, "down": down, "up": up,
        }



def decoy_case(binary):
    with owner(binary) as lab, socket.socket() as foreign, socket.socket(socket.AF_UNIX) as unix:
        foreign.bind(("127.0.0.1", 0))
        foreign.listen()
        with socket.socket() as peer:
            peer.settimeout(1)
            peer.connect(foreign.getsockname())
            connection, _ = foreign.accept()
            connection.close()

        snapshot = lab.root / "snapshot"
        snapshot.write_bytes(b"fixture-old")
        observed = identity(snapshot)
        assert assess(observed, identity(snapshot)) == "release-unproven"
        snapshot.rename(lab.root / "earlier")
        snapshot.write_bytes(b"decoy")
        assert assess(observed, identity(snapshot)) == "identity-changed"
        assert snapshot.read_bytes() == b"decoy"
        assert (lab.root / "earlier").read_bytes() == b"fixture-old"

        unix.bind(str(lab.endpoint))
        unix.listen()
        old_socket = identity(lab.endpoint)
        lab.endpoint.rename(lab.runtime / "earlier.sock")
        with socket.socket(socket.AF_UNIX) as replacement:
            replacement.bind(str(lab.endpoint))
            replacement.listen()
            assert assess(old_socket, identity(lab.endpoint)) == "identity-changed"
            with socket.socket(socket.AF_UNIX) as peer:
                peer.settimeout(1)
                peer.connect(str(lab.endpoint))
                connection, _ = replacement.accept()
                connection.close()

        # Same PID, different start identity. There is no signal side effect.
        assert assess((os.getpid(), 1), (os.getpid(), 2)) == "identity-changed"
        assert assess(None, foreign.getsockname()) == "ownership-unknown"
        assert listening(foreign.getsockname()[1])
        return {"case": "decoys", "file": "preserved", "socket": "preserved",
                "foreign-listener": "preserved", "pid-reuse": "identity-changed"}


def concurrency_case(binary, verify_recovery=False):
    with owner(binary) as lab, socket.socket() as decoy:
        decoy.bind(("127.0.0.1", 0))
        decoy.listen()
        decoy_port = decoy.getsockname()[1]
        port, config = lab.config()
        predecessor = lab.daemon()
        lab.pause(port, "drain")
        assert lab.result(lab.start("up", "--config", str(config))) == "connected"
        worker = lab.control(port, "engine")
        request = lab.start("down")
        wait_for(lambda: (worker / "draining").exists(), "interrupted drain")
        predecessor.kill()
        assert predecessor.wait(timeout=3) == -9
        assert lab.result(request) == "outcome-unknown"

        old_socket = identity(lab.endpoint)
        snapshots = list(lab.root.glob("moth-config-*.json"))
        assert len(snapshots) == 1 and listening(port)
        assert assess(None, old_socket) == "ownership-unknown"
        assert assess(None, identity(snapshots[0])) == "ownership-unknown"
        assert not locked(lab.lock)

        # Observer owns this private endpoint and prepares a second baseline.
        # The observation-only classifier receives neither this path nor teardown authority.
        lab.endpoint.rename(lab.runtime / "departed.sock")
        contenders = [lab.start("__daemon"), lab.start("__daemon")]
        wait_for(lambda: identity(lab.endpoint), "successor endpoint")
        wait_for(lambda: sum(p.poll() is None for p in contenders) == 1, "one lock holder")
        assert lab.result(lab.start("status", "--json")) == "disconnected"
        assert assess(old_socket, identity(lab.endpoint)) == "identity-changed"
        assert assess(None, identity(snapshots[0])) == "ownership-unknown"

        # Successor sees no legitimate connected session while the old engine
        # owns the port. Only the independent lab can release that engine.
        client = lab.start("up", "--config", str(config))
        if verify_recovery:
            stdout, stderr = client.communicate(timeout=12)
            assert client.returncode == 1 and not stdout
            assert b"ProxyPortOccupied" in stderr
            assert b"Inspect the configured loopback proxy listener" in stderr
            assert b"fixture-only" not in stderr and str(lab.root).encode() not in stderr
            assert locked(worker / "lease") and listening(port)
            assert listening(decoy_port)
            blocked = "proxy-port-occupied"
        else:
            blocked = lab.result(client)
            assert blocked in ("readiness-failed", "child-exited", "conflict", "proxy-port-occupied")
        (worker / "release").touch()
        wait_for(lambda: not locked(worker / "lease"), "orphan drain completion")
        assert not listening(port)
        snapshots[0].unlink()
        (lab.root / f"{port}-pause-drain").unlink()

        assert lab.result(lab.start("down")) == "disconnected"
        assert lab.result(lab.start("up", "--config", str(config))) == "connected"
        status_client = lab.start("status", "--json")
        stdout, stderr = status_client.communicate(timeout=4)
        assert status_client.returncode == 0 and not stderr
        active = json.loads(stdout)
        assert active["phase"] == "connected" and active["ready_at_unix_ms"]
        assert lab.result(lab.start("down")) == "disconnected"
        ledger = lab.start("status", "--json")
        stdout, stderr = ledger.communicate(timeout=4)
        assert ledger.returncode == 0 and not stderr
        drained = json.loads(stdout)
        assert drained["phase"] == "disconnected" and drained["outstanding"] == []
        assert listening(decoy_port)
        live = next(p for p in contenders if p.poll() is None)
        live.terminate()
        assert lab.result(live) == "ok"
        final = lab.inventory()
        assert final == {
            "engine": 0, "helper": 0, "listener": 0, "snapshot": 0,
            "lock-file": True, "lock-held": False, "socket": False,
        }
        assert assess(old_socket, identity(lab.endpoint)) == "absent"
        assert assess(None, identity(snapshots[0])) == "absent"
        return {"case": "concurrent-start-and-interrupted-drain",
                "while-orphan-listens": blocked, "final": final,
                "fresh-client-ready": True, "decoy-preserved": True, "outstanding": []}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--verify-recovery", action="store_true",
                        help="require exact recovery diagnostics and verify an explicit retry")
    args = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("The experiment requires macOS")
    binary = args.binary.resolve(strict=True)
    build = subprocess.check_output(["/usr/bin/sw_vers", "-buildVersion"], text=True).strip()
    print(json.dumps({
        "macos": platform.mac_ver()[0], "build": build,
        "architecture": platform.machine(), "engine": "synthetic Xray 26.11.9",
    }), flush=True)
    for stage in STAGES:
        for victim in ("child", "daemon"):
            print(json.dumps(crash_case(binary, stage, victim, args.verify_recovery)), flush=True)
    print(json.dumps(decoy_case(binary)), flush=True)
    for trial in (1, 2, 3):
        print(json.dumps(dict(concurrency_case(binary, args.verify_recovery), trial=trial)), flush=True)


if __name__ == "__main__":
    main()
