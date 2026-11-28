"""Measure short pauses of an owned loopback Xray peer."""

import contextlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import uuid

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from control import certificate, held_check, negotiate, port, process, rebind, record, tls_origin, wait_port


def cli(binary, env, *args):
    reply = subprocess.run([binary, *args], env=env, capture_output=True, timeout=20)
    if reply.returncode:
        raise RuntimeError(f"{args[0]} exited with status {reply.returncode}")
    if "--json" in args:
        return json.loads(reply.stdout)


@contextlib.contextmanager
def paused(peer, label, seconds):
    peer.send_signal(signal.SIGSTOP)
    try:
        deadline = time.monotonic() + 1
        while time.monotonic() < deadline:
            state = subprocess.check_output(
                ["/bin/ps", "-o", "state=", "-p", str(peer.pid)], timeout=1
            ).strip()
            if state.startswith(b"T"):
                break
            time.sleep(0.01)
        else:
            raise RuntimeError("owned Xray peer did not enter stopped state")
        started = time.monotonic_ns()
        record("peer_stopped", request=label, requested_s=seconds)
        yield started + seconds * 1_000_000_000
    finally:
        peer.send_signal(signal.SIGCONT)
        resumed = time.monotonic_ns()
        if "started" in locals():
            record("peer_resumed", request=label, paused_ms=(resumed - started) / 1e6)


@contextlib.contextmanager
def launch_check(binary, env, origin):
    record("check_started", request=origin.request_label)
    with subprocess.Popen(
        [binary, "check", "--origin", f"https://127.0.0.1:{origin.server_port}", "--json"],
        env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    ) as child:
        try:
            yield child
        finally:
            if child.poll() is None:
                child.kill()
                child.wait(2)


def run_case(binary, env, peer, listener, origin, seconds, stage, ready):
    label = origin.request_label
    before = cli(binary, env, "observe", "--json")
    previous = before["observations"]["check"]

    def verify_while_paused(child, deadline):
        negotiate(listener)
        pending = cli(binary, env, "observe", "--json")
        assert pending["phase"] == "connected"
        assert pending["generation"] == ready["generation"]
        assert pending["ready_at_unix_ms"] == ready["ready_at_unix_ms"]
        assert pending["observations"]["check"] == previous
        record("observe_while_paused", request=label, snapshot=pending)
        remaining = (deadline - time.monotonic_ns()) / 1e9
        if remaining > 0:
            time.sleep(remaining)
        assert child.poll() is None, "check ended before the peer resumed"
        record("pending_at_resume_barrier", request=label,
               origin_received=origin.received.is_set())

    record("case", request=label, stage=stage, seconds=seconds)
    started = time.monotonic_ns()
    if stage == "before":
        origin.release.set()
        with contextlib.ExitStack() as pending:
            with paused(peer, label, seconds) as deadline:
                child = pending.enter_context(launch_check(binary, env, origin))
                verify_while_paused(child, deadline)
                assert not origin.received.is_set()
            return finish(child, origin, started, ready)

    with held_check(binary, env, origin) as child:
        with paused(peer, label, seconds) as deadline:
            origin.release.set()
            assert origin.finished.wait(1), "origin did not write while peer was stopped"
            verify_while_paused(child, deadline)
        return finish(child, origin, started, ready)


def finish(child, origin, started, ready):
    output, _ = child.communicate(timeout=12)
    assert origin.received.is_set() and origin.finished.wait(2)
    assert child.returncode == 0, "check did not recover after the peer resumed"
    result = json.loads(output)
    assert result["phase"] == "connected"
    assert result["generation"] == ready["generation"]
    assert result["ready_at_unix_ms"] == ready["ready_at_unix_ms"]
    assert result["observations"]["check"]["outcome"] == "reachable"
    record("check_finished", request=origin.request_label, snapshot=result,
           wall_ms=(time.monotonic_ns() - started) / 1e6)
    return result


def verify(binary, root, stack, repetitions):
    key, cert = certificate(root)
    env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"),
               MOTH_RUNTIME_DIR=str(root / "run"), TMPDIR=str(root), SSL_CERT_FILE=str(cert))
    cases = [(r, seconds, stage) for r in range(1, repetitions + 1)
             for seconds in (1, 5, 9) for stage in ("before", "after")]
    origins = [tls_origin(stack, cert, key, f"{stage}-{seconds}s-r{r}")
               for r, seconds, stage in cases]
    origin_ports = ",".join(str(origin.server_port) for origin in origins)
    socks, peer_port = port(), port()
    assert socks != peer_port
    credential = str(uuid.uuid4())
    server, client = root / "peer.json", root / "client.json"
    server.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "port": peer_port, "protocol": "vless",
                      "settings": {"clients": [{"id": credential}], "decryption": "none"}}],
        "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [
            {"action": "allow", "ip": ["127.0.0.1"], "port": origin_ports}
        ]}}],
    }))
    client.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "protocol": "socks", "port": socks}],
        "outbounds": [{"protocol": "vless", "settings": {
            "address": "127.0.0.1", "port": peer_port, "id": credential, "encryption": "none",
        }}],
    }))
    peer = stack.enter_context(process("xray", "run", "-config", server))
    wait_port(peer_port, peer)
    with subprocess.Popen([binary, "__daemon"], env=env, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL) as daemon:
        try:
            endpoint = root / "run/control.sock"
            deadline = time.monotonic() + 5
            while not endpoint.exists() and daemon.poll() is None and time.monotonic() < deadline:
                time.sleep(0.025)
            assert endpoint.exists(), "daemon did not bind"
            cli(binary, env, "up", "--config", str(client))
            ready = cli(binary, env, "observe", "--json")
            record("ready", snapshot=ready)
            for (_, seconds, stage), origin in zip(cases, origins):
                result = run_case(binary, env, peer, socks, origin, seconds, stage, ready)
                assert cli(binary, env, "observe", "--json")["observations"]["check"] == result["observations"]["check"]
            cli(binary, env, "down")
            drained = cli(binary, env, "status", "--json")
            assert drained["phase"] == "disconnected" and not drained["outstanding"]
            rebind(socks)
            record("drained", snapshot=drained)
        finally:
            daemon.terminate()
            try:
                daemon.wait(8)
            except subprocess.TimeoutExpired:
                daemon.kill()
                daemon.wait(2)
                raise
        assert daemon.returncode == 0 and not endpoint.exists()
        assert not list(root.glob("moth-config-*"))
    peer.terminate()
    peer.wait(4)
    rebind(peer_port)
    record("fixtures_released")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit("usage: run.py /path/to/moth [repetitions]")
    repetitions = int(sys.argv[2]) if len(sys.argv) == 3 else 3
    assert repetitions > 0
    record("environment", os=subprocess.check_output(["sw_vers"], text=True).splitlines(),
           arch=os.uname().machine, revision=subprocess.check_output(
               ["git", "rev-parse", "--short", "HEAD"], text=True
           ).strip(), xray=subprocess.check_output(["xray", "version"], text=True).splitlines()[0],
           topology="loopback", repetitions=repetitions)
    with tempfile.TemporaryDirectory(prefix="moth-short-") as directory, contextlib.ExitStack() as stack:
        verify(os.path.abspath(sys.argv[1]), Path(directory), stack, repetitions)
