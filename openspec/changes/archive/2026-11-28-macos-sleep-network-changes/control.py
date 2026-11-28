"""Collect a no-transition trace using Moth, a loopback Xray peer and a TLS origin."""

import contextlib
import http.server
import json
import os
from pathlib import Path
import socket
import signal
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import uuid

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tests/fixtures"))
from profile_peer import certificate, port, process, wait_port


def stamp():
    return {
        "utc_ns": time.time_ns(),
        "awake_ns": time.clock_gettime_ns(time.CLOCK_UPTIME_RAW),
        "continuous_ns": time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW),
    }


def record(event, **fields):
    print(json.dumps({"event": event, **stamp(), **fields}), flush=True)


class Origin(http.server.BaseHTTPRequestHandler):
    def do_HEAD(self):
        if self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}":
            self.send_error(400)
            return
        record("origin_received", request=self.server.request_label)
        self.server.received.set()
        if not self.server.release.wait(7):
            self.send_error(503)
            return
        self.send_response(204)
        try:
            self.end_headers()
        except (BrokenPipeError, ConnectionResetError):
            record("origin_client_closed", request=self.server.request_label)
        else:
            record("origin_replied", request=self.server.request_label, status=204)
        finally:
            self.server.finished.set()

    def log_message(self, *_args):
        pass


def tls_origin(stack, cert, key, label):
    origin = stack.enter_context(http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin))
    origin.received, origin.release, origin.finished = (threading.Event() for _ in range(3))
    origin.request_label = label
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    origin.socket = context.wrap_socket(origin.socket, server_side=True)
    thread = threading.Thread(target=origin.serve_forever, daemon=True)
    thread.start()
    stack.callback(origin.shutdown)
    stack.callback(origin.release.set)

    return origin


@contextlib.contextmanager
def held_check(binary, env, origin):
    origin_url = f"https://127.0.0.1:{origin.server_port}"
    record("check_started", request=origin.request_label)
    with subprocess.Popen([binary, "check", "--origin", origin_url, "--json"], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as check:
        try:
            assert origin.received.wait(5), "controlled TLS origin did not receive HEAD"
            yield check
        finally:
            origin.release.set()
            if check.poll() is None:
                check.kill()
                check.wait(2)


def cancel_and_release(check, origin):
    _, error = check.communicate(timeout=5)
    assert check.returncode != 0 and b"cancel" in error.lower(), "held check was not cancelled"
    record("check_cancelled", request=origin.request_label, exit=check.returncode)
    origin.release.set()
    assert origin.finished.wait(3), "origin could not finish old response"


def rebind(number):
    with socket.socket() as probe:
        probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        probe.bind(("127.0.0.1", number))


def negotiate(number):
    with socket.create_connection(("127.0.0.1", number), timeout=2) as probe:
        probe.sendall(b"\x05\x01\x00")
        with probe.makefile("rb") as stream:
            assert stream.read(2) == b"\x05\x00"


def verify_races(binary, env, cli, client, listener, down_origin, switch_origin, replacement_origin):
    def observe():
        return cli("observe", "--json")

    def start():
        cli("up", "--config", str(client))
        return observe()

    record("expected_races", old_check="cancelled", replacement_check=None,
           replacement_generation="strictly newer", old_listener="released")
    old = start()
    record("down_race_old", snapshot=old)
    with held_check(binary, env, down_origin) as check:
        assert observe()["generation"] == old["generation"]
        cli("down")
        drained = observe()
        assert drained["phase"] == "disconnected" and drained["outstanding"] == []
        assert drained["generation"] == old["generation"]
        record("down_race_drained", snapshot=drained)
        rebind(listener)
        record("down_race_old_listener_released")
        cancel_and_release(check, down_origin)
    old = start()
    assert old["generation"] > drained["generation"]
    assert old["observations"]["check"] is None
    record("switch_race_old", snapshot=old)

    replacement_port = port()
    replacement = client.with_name("replacement.json")
    config = json.loads(client.read_text())
    config["inbounds"][0]["port"] = replacement_port
    replacement.write_text(json.dumps(config))
    profile = cli("profile", "add", "--config", str(replacement), "--name", "Fixture")
    with held_check(binary, env, switch_origin) as check:
        assert observe()["generation"] == old["generation"]
        cli("switch", "--profile", profile)
        active = observe()
        assert active["phase"] == "connected" and active["generation"] > old["generation"]
        assert active["observations"]["check"] is None
        record("switch_race_replacement", snapshot=active)
        rebind(listener)
        record("switch_race_old_listener_released")
        cancel_and_release(check, switch_origin)
    after_late_reply = observe()
    assert after_late_reply["generation"] == active["generation"]
    assert after_late_reply["observations"]["check"] is None
    record("switch_race_after_late_reply", snapshot=after_late_reply)
    negotiate(replacement_port)
    record("switch_race_replacement_socks_negotiated")

    with held_check(binary, env, replacement_origin) as check:
        replacement_origin.release.set()
        output, _ = check.communicate(timeout=5)
        assert check.returncode == 0, "replacement check failed"
    fresh = json.loads(output)
    assert fresh["generation"] == active["generation"]
    assert fresh["observations"]["check"]["outcome"] == "reachable"
    record("switch_race_fresh_check", snapshot=fresh)
    cli("down")
    drained = observe()
    assert drained["phase"] == "disconnected" and drained["outstanding"] == []
    rebind(replacement_port)
    record("switch_race_replacement_released", snapshot=drained)


def peer_loss(binary, env, cli, client, listener, remote, server, origins, peer):
    baseline, held, offline, restored, stalled = origins

    def check(origin, expect_success):
        origin.release.set()
        url = f"https://127.0.0.1:{origin.server_port}"
        result = subprocess.run([binary, "check", "--origin", url, "--json"], env=env,
                                capture_output=True, timeout=15)
        assert (result.returncode == 0) == expect_success
        snapshot = json.loads(result.stdout)
        assert (snapshot["observations"]["check"]["outcome"] == "reachable") == expect_success
        assert origin.received.is_set() == expect_success
        record("check_result", request=origin.request_label, exit=result.returncode, snapshot=snapshot)
        return snapshot

    def stop_peer(child):
        child.terminate()
        child.wait(3)
        rebind(remote)

    def same_session(snapshot):
        assert snapshot["phase"] == "connected"
        assert snapshot["generation"] == initial["generation"]
        assert snapshot["ready_at_unix_ms"] == initial["ready_at_unix_ms"]

    stop_peer(peer)
    cli("up", "--config", str(client))
    negotiate(listener)
    initial = cli("status", "--json")
    record("startup_without_peer", snapshot=initial)
    assert initial["phase"] == "connected"
    with process("xray", "run", "-config", server) as active_peer:
        wait_port(remote, active_peer)
        previous = check(baseline, True)["observations"]["check"]
        stop_peer(active_peer)
        negotiate(listener)
        snapshot = cli("observe", "--json")
        same_session(snapshot)
        assert snapshot["observations"]["check"] == previous
        record("peer_offline_before_recheck", snapshot=snapshot)
        same_session(check(offline, False))

    with process("xray", "run", "-config", server) as active_peer:
        wait_port(remote, active_peer)
        active_peer.send_signal(signal.SIGSTOP)
        try:
            negotiate(listener)
            with socket.create_connection(("127.0.0.1", remote), timeout=2):
                record("stalled_peer_tcp_accept_queue_reachable")
            start = time.monotonic_ns()
            timeout_snapshot = check(stalled, False)
            same_session(timeout_snapshot)
            record("stalled_peer_completed", wall_ms=(time.monotonic_ns()-start)/1e6)
        finally:
            active_peer.send_signal(signal.SIGCONT)
        with held_check(binary, env, held) as pending:
            stop_peer(active_peer)
            record("peer_stopped_during_head")
            held.release.set()
            output, _ = pending.communicate(timeout=15)
            assert pending.returncode != 0 and held.finished.wait(3)
            snapshot = json.loads(output)
            same_session(snapshot)
            assert snapshot["observations"]["check"]["outcome"] != "reachable"
            assert cli("observe", "--json")["observations"]["check"] == snapshot["observations"]["check"]
            record("interrupted_result", snapshot=snapshot, exit=pending.returncode)
        negotiate(listener)
    start = time.monotonic_ns()
    with process("xray", "run", "-config", server) as recovered_peer:
        wait_port(remote, recovered_peer)
        ready = time.monotonic_ns()
        same_session(check(restored, True))
        end = time.monotonic_ns()
        record("peer_recovery", from_launch_ms=(end-start)/1e6, from_port_probe_ms=(end-ready)/1e6)
    cli("down")
    snapshot = cli("status", "--json")
    assert snapshot["phase"] == "disconnected" and not snapshot["outstanding"]
    rebind(listener)
    record("outage_drained", snapshot=snapshot)


def verify(binary, root, stack, outage=False):
    key, cert = certificate(root)
    env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"),
               MOTH_RUNTIME_DIR=str(root / "run"), TMPDIR=str(root),
               SSL_CERT_FILE=str(cert))

    def cli(*args):
        result = subprocess.run([binary, *args], env=env,
                                capture_output=True, text=True, timeout=25)
        if result.returncode:
            raise RuntimeError(f"Moth {args[0]} failed with exit {result.returncode}")
        return json.loads(result.stdout) if "--json" in args else result.stdout.strip()

    origin = tls_origin(stack, cert, key, "baseline" if outage else "control-head")
    down_origin = tls_origin(stack, cert, key, "interrupted" if outage else "down-held-head")
    switch_origin = tls_origin(stack, cert, key, "offline" if outage else "switch-held-head")
    replacement_origin = tls_origin(stack, cert, key, "restored" if outage else "replacement-head")

    origins = [origin, down_origin, switch_origin, replacement_origin]
    if outage:
        origins.append(tls_origin(stack, cert, key, "stalled"))
    origin_ports = ",".join(str(item.server_port) for item in origins)
    listener, remote = port(), port()
    if listener == remote:
        raise RuntimeError("fixture selected duplicate ports")
    credential = str(uuid.uuid4())
    server, client = root / "peer.json", root / "client.json"
    server.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "port": remote, "protocol": "vless",
                      "settings": {"clients": [{"id": credential}], "decryption": "none"}}],
        "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [
            {"action": "allow", "ip": ["127.0.0.1"], "port": origin_ports}
        ]}}],
    }))
    client.write_text(json.dumps({
        "inbounds": [{"listen": "127.0.0.1", "protocol": "socks", "port": listener}],
        "outbounds": [{"protocol": "vless", "settings": {
            "address": "127.0.0.1", "port": remote, "id": credential, "encryption": "none",
        }}],
    }))

    peer = stack.enter_context(process("xray", "run", "-config", server))
    wait_port(remote, peer)
    # Pass private runtime paths to the explicitly owned daemon and every CLI.
    with subprocess.Popen([binary, "__daemon"], env=env, stdin=subprocess.DEVNULL,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as daemon:
        try:
            deadline = time.monotonic() + 5
            endpoint = root / "run/control.sock"
            while not endpoint.exists() and daemon.poll() is None and time.monotonic() < deadline:
                time.sleep(0.025)
            if not endpoint.exists():
                raise RuntimeError("fixture daemon did not bind")

            if outage:
                peer_loss(binary, env, cli, client, listener, remote, server,
                          origins, peer)
            else:
                record("expected", phase="connected", protocol="socks5", check="reachable",
                       origin_status=204, stable_generation=True, drained_outstanding=[])
                cli("up", "--config", str(client))
                initial = cli("status", "--json")
                record("up", snapshot=initial)
                assert initial["phase"] == "connected" and initial["ready_at_unix_ms"] is not None
                negotiate(listener)
                record("socks_negotiated")
                record("observe_before", snapshot=cli("observe", "--json"))
                with held_check(binary, env, origin) as check:
                    time.sleep(2)
                    pending = cli("observe", "--json")
                    record("observe_pending", snapshot=pending)
                    assert pending["generation"] == initial["generation"]
                    assert pending["observations"]["check"] is None
                    origin.release.set()
                    output, _ = check.communicate(timeout=5)
                    assert check.returncode == 0, "check failed after origin release"
                result = json.loads(output)
                record("check_finished", snapshot=result)
                assert result["generation"] == initial["generation"]
                assert result["observations"]["protocol"] == "socks5"
                assert result["observations"]["check"]["outcome"] == "reachable"
                assert result["observations"]["check"]["elapsed_ms"] >= 2000
                assert cli("observe", "--json")["observations"]["check"] == result["observations"]["check"]
                cli("down")
                drained = cli("status", "--json")
                record("down", snapshot=drained)
                assert drained["phase"] == "disconnected" and drained["outstanding"] == []
                rebind(listener)
                record("listener_released")
                verify_races(binary, env, cli, client, listener, down_origin, switch_origin,
                             replacement_origin)

        finally:
            daemon.terminate()
            try:
                daemon.wait(8)
            except subprocess.TimeoutExpired:
                daemon.kill()
                daemon.wait(2)
                raise RuntimeError("fixture daemon needed forced cleanup")
        assert daemon.returncode == 0 and not endpoint.exists()
        assert not list(root.glob("moth-config-*"))
        record("daemon_released")


if __name__ == "__main__":
    outage = sys.argv[2:] == ["--peer-loss"]
    if len(sys.argv) != 2 and not outage:
        raise SystemExit("usage: control.py /path/to/moth [--peer-loss]")

    with tempfile.TemporaryDirectory(prefix="moth-sleep-") as directory, contextlib.ExitStack() as stack:
        record("environment", os=subprocess.check_output(["sw_vers"], text=True).splitlines(),
               arch=os.uname().machine, python=sys.version.split()[0],
               rust=subprocess.check_output(["rustc", "--version"], text=True).strip(),
               xray=subprocess.check_output(["xray", "version"], text=True).splitlines()[0],
               kernel=os.uname().release, topology="loopback",
               precision="nanoseconds", transition="peer-loss" if outage else "none")
        verify(os.path.abspath(sys.argv[1]), Path(directory), stack, outage)
