"""Exercise client loss and repeated recovery using real Xray on loopback."""
import argparse
import collections
import contextlib
import json
import os
import re
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time
import uuid

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from control import certificate, held_check, negotiate, port, process, rebind, tls_origin, wait_port


def record(event, **fields):
    print(json.dumps(dict(event=event, **fields)), flush=True)


def eventual(predicate, label, seconds=3):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(.01)
    raise AssertionError(label)


def inspect(*args):
    return subprocess.run(args, capture_output=True, text=True, timeout=3).stdout.splitlines()


def descriptors(pid):
    return sum(line[1:].isdigit() for line in inspect("/usr/sbin/lsof", "-nP", "-p", str(pid), "-Ff")
               if line.startswith("f"))


def listener_owner(number):
    return [int(i) for i in inspect("/usr/sbin/lsof", "-nP", "-a",
                                    f"-iTCP:{number}", "-sTCP:LISTEN", "-t")]


class Lab:
    def __init__(self, binary, root, stack, verify_progress):
        self.binary, self.root = binary, root
        self.verify_progress = verify_progress
        self.runtime = root / "run"
        self.runtime.mkdir(mode=0o700)
        key, cert = certificate(root)
        self.env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"),
                        MOTH_RUNTIME_DIR=str(self.runtime), TMPDIR=str(root), SSL_CERT_FILE=str(cert))
        self.origins = {label: tls_origin(stack, cert, key, label) for label in
                        ("detached-complete", "detached-overlap", "detached-down",
                         "detached-switch", "offline", "reachable")}
        self.origins["reachable"].release.set()
        self.origins["offline"].release.set()
        self.initial, self.replacement, self.remote = port(), port(), port()
        assert len({self.initial, self.replacement, self.remote}) == 3
        credential = str(uuid.uuid4())
        self.server = root / "peer.json"
        self.server.write_text(json.dumps({
            "inbounds": [{"listen": "127.0.0.1", "port": self.remote, "protocol": "vless",
                          "settings": {"clients": [{"id": credential}], "decryption": "none"}}],
            "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [{
                "action": "allow", "ip": ["127.0.0.1"],
                "port": ",".join(str(origin.server_port) for origin in self.origins.values()),
            }]}}],
        }))
        self.client = root / "client.json"
        replacement = root / "replacement.json"
        for file, listener in ((self.client, self.initial), (replacement, self.replacement)):
            file.write_text(json.dumps({
                "inbounds": [{"listen": "127.0.0.1", "protocol": "socks", "port": listener}],
                "outbounds": [{"protocol": "vless", "settings": {
                    "address": "127.0.0.1", "port": self.remote, "id": credential,
                    "encryption": "none",
                }}],
            }))
        self.daemon = subprocess.Popen(
            [binary, "__daemon"], env=self.env, stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        stack.callback(self.stop_daemon)
        eventual(lambda: (self.runtime / "control.sock").exists(), "daemon did not bind")
        self.profile = self.cli("profile", "add", "--config", str(replacement), "--name", "Fixture")
        self.idle_fds = descriptors(self.daemon.pid)
        assert self.idle_fds > 0

    def stop_daemon(self):
        self.daemon.terminate()
        try:
            self.daemon.wait(8)
        except subprocess.TimeoutExpired:
            self.daemon.kill()
            self.daemon.wait(2)
            raise AssertionError("daemon required forced teardown") from None
        assert self.daemon.returncode == 0
        assert not (self.runtime / "control.sock").exists()
        assert self.snapshots() == 0

    def run(self, *args):
        return subprocess.run([self.binary, *args], env=self.env, capture_output=True, timeout=15)

    def cli(self, *args):
        result = self.run(*args)
        assert result.returncode == 0, f"{args[0]} exit {result.returncode}"
        return json.loads(result.stdout) if "--json" in args else result.stdout.decode().strip()

    def check(self, label):
        origin = self.origins[label]
        return self.run("check", "--origin", f"https://127.0.0.1:{origin.server_port}", "--json")

    def observe(self):
        return self.cli("observe", "--json")

    def up(self):
        self.cli("up", "--config", str(self.client))
        return self.cli("status", "--json")

    def snapshots(self):
        return len(list(self.root.glob("moth-config-*")))

    def children(self):
        return [int(i) for i in inspect("/usr/bin/pgrep", "-P", str(self.daemon.pid))]

    def engine(self, listener):
        owners = listener_owner(listener)
        assert len(owners) == 1 and owners[0] in self.children()
        return owners[0]

    def drained(self, *former_engines):
        state = self.cli("status", "--json")
        assert state["phase"] == "disconnected" and state["outstanding"] == []
        eventual(lambda: not self.children(), "daemon still has child processes")
        assert all(descriptors(pid) == 0 for pid in former_engines)
        assert self.snapshots() == 0
        rebind(self.initial)
        rebind(self.replacement)
        count = descriptors(self.daemon.pid)
        assert count == self.idle_fds, "daemon descriptor count did not return to initial idle"
        return count


def outcome(result):
    state = json.loads(result.stdout)
    return state["generation"], state["observations"]["check"]["outcome"]


def disconnect_cases(lab):
    for action in ("complete", "down", "switch"):
        old = lab.up()
        old_pid = lab.engine(lab.initial)
        previous = None
        if lab.verify_progress:
            assert lab.observe()["observations"]["check_progress"] == "idle"
            seeded = lab.check("reachable")
            assert seeded.returncode == 0
            previous = json.loads(seeded.stdout)["observations"]["check"]
        origin = lab.origins[f"detached-{action}"]
        with held_check(lab.binary, lab.env, origin) as initiating:
            initiating.kill()
            assert initiating.wait(2) == -9
            assert lab.cli("status", "--json")["generation"] == old["generation"]
            pending = lab.observe()
            assert pending["observations"]["check"] == previous
            if lab.verify_progress:
                assert pending["observations"]["check_progress"] == "checking"
                human = lab.cli("observe")
                if "Check progress: Checking" in human:
                    assert str(previous["observed_at_unix_ms"]) in human
                else:
                    assert "Check progress   Checking" in human
                    assert re.search(r"Last check +Passed · \d+ ms · \d+ (?:ms|s|min|h) ago", human)
                assert "127.0.0.1" not in human
                assert not lab.origins["detached-overlap"].received.is_set()
            overlapping = lab.check("detached-overlap")
            assert overlapping.returncode != 0 and not overlapping.stdout
            assert not lab.origins["detached-overlap"].received.is_set()
            if lab.verify_progress:
                assert b"check" in overlapping.stderr.lower()
                assert b"already in progress" in overlapping.stderr.lower()
            else:
                assert b"conflict" in overlapping.stderr.lower()
            independent = "conflict"
            if action == "down":
                lab.cli("down")
                lab.drained(old_pid)
            if action == "switch":
                lab.cli("switch", "--profile", lab.profile)
                replacement = lab.observe()
                assert replacement["generation"] > old["generation"]
                assert replacement["observations"]["check"] is None
                rebind(lab.initial)
                assert descriptors(old_pid) == 0
            origin.release.set()
            assert origin.finished.wait(3)
            if action == "complete":
                eventual(lambda: lab.observe()["observations"]["check"] != previous,
                         "detached check did not publish")
                current = lab.observe()
                assert current["generation"] == old["generation"]
                assert current["observations"]["check"]["outcome"] == "reachable"
            else:
                assert lab.observe()["observations"]["check"] is None
            if lab.verify_progress:
                assert lab.observe()["observations"]["check_progress"] == "idle"
            if action != "down":
                fresh = lab.check("reachable")
                assert fresh.returncode == 0
                assert outcome(fresh) == (lab.observe()["generation"], "reachable")
                pid = lab.engine(lab.replacement) if action == "switch" else old_pid
                lab.cli("down")
                lab.drained(old_pid, pid)
            record("detached-check", action=action, client_exit=-9, concurrent_check=independent,
                   recorded_result="reachable" if action == "complete" else None,
                   fresh_check="reachable" if action != "down" else None, drained=True)


def measure(timings, label, operation):
    start = time.monotonic_ns()
    result = operation()
    timings[label] = round((time.monotonic_ns() - start) / 1e6, 3)
    return result


def cycle(lab, trial):
    timings = {}
    with process("xray", "run", "-config", lab.server) as peer:
        wait_port(lab.remote, peer)
        old = measure(timings, "up", lab.up)
        old_pid = lab.engine(lab.initial)
        engine_fds = descriptors(old_pid)
        daemon_fds = descriptors(lab.daemon.pid)
        assert engine_fds > 0 and lab.snapshots() == 1
        assert outcome(lab.check("reachable")) == (old["generation"], "reachable")
        started = time.monotonic_ns()
        peer.terminate()
        peer.wait(3)
        assert descriptors(peer.pid) == 0
        rebind(lab.remote)
        negotiate(lab.initial)
        loss = lab.check("offline")
        timings["loss_to_failed_check"] = round((time.monotonic_ns() - started) / 1e6, 3)
        loss_generation, loss_result = outcome(loss)
        assert loss.returncode != 0 and loss_generation == old["generation"]
        assert loss_result != "reachable" and not lab.origins["offline"].received.is_set()
        still = lab.cli("status", "--json")
        assert still["phase"] == "connected" and still["ready_at_unix_ms"] == old["ready_at_unix_ms"]
        if lab.verify_progress:
            observed = lab.observe()["observations"]
            assert observed["check_progress"] == "idle"
            assert observed["check"] == json.loads(loss.stdout)["observations"]["check"]
        assert lab.engine(lab.initial) == old_pid and lab.snapshots() == 1
        started = time.monotonic_ns()
        with process("xray", "run", "-config", lab.server) as restored:
            wait_port(lab.remote, restored)
            success = lab.check("reachable")
            timings["restore_to_reachable"] = round((time.monotonic_ns() - started) / 1e6, 3)
            assert success.returncode == 0 and outcome(success) == (old["generation"], "reachable")
            if lab.verify_progress:
                observed = lab.observe()["observations"]
                assert observed["check_progress"] == "idle"
                assert observed["check"] == json.loads(success.stdout)["observations"]["check"]
            assert lab.engine(lab.initial) == old_pid
            measure(timings, "switch", lambda: lab.cli("switch", "--profile", lab.profile))
            new = lab.observe()
            switched_pid = lab.engine(lab.replacement)
            switched_fds = descriptors(switched_pid)
            assert switched_pid != old_pid and descriptors(old_pid) == 0 and switched_fds > 0
            assert new["generation"] > old["generation"] and new["observations"]["check"] is None
            assert lab.snapshots() == 1
            rebind(lab.initial)
            assert outcome(lab.check("reachable")) == (new["generation"], "reachable")
            measure(timings, "down", lambda: lab.cli("down"))
            idle_fds = lab.drained(old_pid, switched_pid)
        assert descriptors(restored.pid) == 0
        rebind(lab.remote)
        record("cycle", trial=trial, duration_ms=timings, loss_result=loss_result,
               old_engine_fds=engine_fds, replacement_engine_fds=switched_fds,
               active_daemon_fds=daemon_fds, idle_daemon_fds=idle_fds,
               active_snapshots=1, final_snapshots=0, peer_port_rebound=True,
               old_engine_reaped=True, replacement_engine_reaped=True)
    return timings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=lambda p: str(Path(p).resolve(strict=True)))
    parser.add_argument("--cycles", type=int, default=32)
    parser.add_argument("--verify-progress", action="store_true")
    args = parser.parse_args()
    if args.cycles < 1:
        parser.error("cycle count must be positive")
    timings = collections.defaultdict(list)
    record("environment", macos=subprocess.check_output(["sw_vers", "-productVersion"], text=True).strip(),
           build=subprocess.check_output(["sw_vers", "-buildVersion"], text=True).strip(),
           arch=os.uname().machine,
           xray=subprocess.check_output(["xray", "version"], text=True).splitlines()[0],
           topology="loopback", cycles=args.cycles)
    with tempfile.TemporaryDirectory(prefix="moth-client-", dir="/private/tmp") as directory:
        with contextlib.ExitStack() as stack:
            lab = Lab(args.binary, Path(directory), stack, args.verify_progress)
            with process("xray", "run", "-config", lab.server) as peer:
                wait_port(lab.remote, peer)
                disconnect_cases(lab)
            rebind(lab.remote)
            for trial in range(1, args.cycles + 1):
                for label, ms in cycle(lab, trial).items():
                    timings[label].append(ms)
            origin_ports = [origin.server_port for origin in lab.origins.values()]
        for number in origin_ports:
            rebind(number)
    assert not Path(directory).exists()
    record("summary", timing_ms={key: {
        "min": min(values), "median": statistics.median(values),
        "p95": sorted(values)[(len(values)*95+99)//100-1], "max": max(values),
    } for key, values in timings.items()}, teardown=True)


if __name__ == "__main__":
    main()
