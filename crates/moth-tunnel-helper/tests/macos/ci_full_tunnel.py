"""Public CLI, labelled Linux receipts and link capture on a disposable Actions Mac."""
import contextlib
import threading
import json
import os
from pathlib import Path
import pty
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time

from ci_link import V4 as PEER, V6 as DNS, both_down, qmp, snapshot
from ci_single_route import route, run
from rig import exchange

V4 = "203.0.113.45"
V6 = "2001:db8:4078::45"
CLI = os.environ.get("MOTH_RIG_CLI", str(Path(os.environ["GITHUB_WORKSPACE"], "target/debug/moth")))
PORT = "40770"


def wait(check, timeout=12):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if check():
            return
        time.sleep(0.1)
    raise RuntimeError(f"deadline exceeded: {check.__name__}")


def transcript(line, timeout=3):
    wait(lambda: line in Path("peer.log").read_text(errors="replace").splitlines(), timeout)


def timeout_evidence(family, address, expected, status):
    # Keep independent observations even if one of the sources has gone away.
    def observe(read, fallback="unavailable"):
        try:
            return read()
        except Exception:
            return fallback

    def peer():
        lines = Path("peer.log").read_text(errors="replace").splitlines()
        if expected in lines:
            return "matched"
        prefix = expected.rsplit(" ", 1)[0]
        if any(line.rsplit(" ", 1)[0] == prefix for line in lines):
            return "unexpected-source"
        return "missing"

    def daemon():
        state = status()
        return f"phase={state['phase']} generation={state['generation']}"

    def interface():
        path = route(address, "-inet6" if family == socket.AF_INET6 else "-inet", missing_ok=True)
        return path["interface"] if path else "missing"

    peer_result = observe(peer)
    device = observe(interface)
    state = observe(daemon, "daemon=unavailable") if status else "daemon=inactive"
    print(f"probe timeout peer={peer_result} {state} interface={device}", flush=True)


def exchanges(tunneled, scenario, status=None):
    endpoints = [(socket.AF_INET, PEER, "192.168.247.1"),
                 (socket.AF_INET6, DNS, "fd77:6d6f:7468:11::1")]
    if tunneled:
        endpoints.extend([(socket.AF_INET, V4, None), (socket.AF_INET6, V6, None)])
    channel = os.environ.get("MOTH_RIG_CHANNEL", "workspace")
    install = os.environ.get("MOTH_RIG_INSTALL", "none")
    path = "tunnel" if tunneled else "direct"
    attempt = 0
    for family, address, direct in endpoints:
        for kind, proto in [(socket.SOCK_STREAM, "TCP"), (socket.SOCK_DGRAM, "UDP")]:
            attempt += 1
            nonce = secrets.token_bytes(16)
            expected = f"received {proto} {family.name} {nonce.hex()} {address if tunneled else direct}"
            context = f"attempt={attempt} scenario={scenario} channel={channel} install={install} path={path}"
            try:
                exchange(family, address, kind, nonce=nonce, context=context)
            except TimeoutError:
                with contextlib.suppress(Exception):
                    timeout_evidence(family, address, expected, status)
                raise
            transcript(expected)


def named_profile(env, directory, pin):
    editor = directory / "editor"
    editor.write_text("#!/bin/sh\ncat > \"$1\" <<'END'\n[profiles.lab]\n"
                      f"url='vless://561311a8-7156-420a-b86b-6694ea6ab873@{PEER}:{PORT}?encryption=none&security=tls&sni=connectivitycheck.gstatic.com&pcs={pin}'\n"
                      f"tunnel_dns='{DNS}'\nEND\n")
    editor.chmod(0o700)
    master, slave = pty.openpty()
    try:
        subprocess.run([CLI, "edit"], env=dict(env, VISUAL=str(editor)), stdin=slave, stdout=slave,
                       stderr=subprocess.PIPE, timeout=6, check=True)
    finally:
        os.close(slave)
        os.close(master)


def capture(path, interface, *filters):
    return subprocess.Popen(["sudo", "-n", "/usr/sbin/tcpdump", "--immediate-mode", "-U", "-n", "-s", "0",
                             "-i", interface, "-w", str(path), *filters], stderr=subprocess.PIPE)


def stop_capture(observer):
    if observer.poll() is not None:
        return
    subprocess.run(["sudo", "-n", "pkill", "-INT", "-P", str(observer.pid)])
    if observer.poll() is None:
        subprocess.run(["sudo", "-n", "kill", "-INT", str(observer.pid)])
    observer.wait(timeout=4)


def experimental_packet():
    label = secrets.token_hex(16)
    run("sudo", "-n", "/usr/bin/python3", "-I", "-S", "-c",
        "import socket,sys; s=socket.socket(socket.AF_INET,socket.SOCK_RAW,253); "
        "s.sendto(sys.argv[2].encode(),(sys.argv[1],0)); s.close()", PEER, label)
    return label


def labelled_packet(path, label):
    # Filter by protocol, then check the original packet bytes. Text rendering
    # can insert line breaks into a captured payload.
    packets = subprocess.check_output(["/usr/sbin/tcpdump", "-r", str(path), "-w", "-", "ip proto 253"],
                                      timeout=4)
    return label.encode("ascii") in packets


def assert_capture(path):
    def packets(predicate):
        return run("/usr/sbin/tcpdump", "-nn", "-r", str(path), predicate)
    outer = packets("tcp port 40770").splitlines()
    assert outer, "missing engine transport"
    assert not packets("port 40771 or port 53 or tcp port 443"), "direct application or DNS traffic"
    assert not packets("ip proto 253"), "direct unsupported payload"
    print(f"physical capture: {len(outer)} outer TCP packets, zero direct DNS, HTTPS, echo or protocol 253 packets", flush=True)


def characterize_host_routes():
    """Observe Darwin's host-route arguments on a held, throwaway helper utun."""
    import array
    from ci_commit import CONTROL
    with socket.socket(socket.AF_UNIX) as channel:
        channel.settimeout(8)
        channel.connect(CONTROL)
        channel.sendall(b"FMTH1")
        tag, ancillary, _, _ = channel.recvmsg(1, socket.CMSG_SPACE(4))
        assert tag == b"+" and ancillary[0][:2] == (socket.SOL_SOCKET, socket.SCM_RIGHTS)
        fds = array.array("i")
        fds.frombytes(ancillary[0][2])
        assert len(fds) == 1
        generation = channel.recv(16, socket.MSG_WAITALL)
        with socket.socket(socket.AF_SYSTEM, socket.SOCK_DGRAM, socket.SYSPROTO_CONTROL, fileno=fds[0]) as held:
            name = held.getsockopt(2, 2, 32).rstrip(b"\0").decode()
            run("sudo", "-n", "/sbin/ifconfig", name, "inet", "198.18.0.1", "198.18.0.2", "up")
            run("sudo", "-n", "/sbin/ifconfig", name, "inet6", "fd6d:6f74:6800::1", "prefixlen", "128", "alias")
            for family, address in [("-inet", PEER), ("-inet6", DNS)]:
                print("pre-commit", route(address, family), flush=True)
                result = subprocess.run(["sudo", "-n", "/sbin/route", "-n", "add", family,
                                         "-host", address, "-interface", name],
                                        capture_output=True, text=True, timeout=3)
                # Arguments and both targets here are fixed synthetic fixtures.
                print("host-route trial", result.returncode, result.stdout.strip(), result.stderr.strip(),
                      route(address, family), flush=True)
        channel.sendall(b"D" + generation)
        assert channel.recv(1) == b"+"


def route_replacement(directory, interface, status):
    """Correlate fresh UDP sends, monotonic readiness and physical capture."""
    marker = secrets.token_bytes(12)
    stopped = threading.Event()
    sends = []
    errors = []
    def send(sequence):
        packet = marker + sequence.to_bytes(4, "big")
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
            client.sendto(packet, (V4, 40771))
        return packet
    def traffic():
        while not stopped.is_set():
            try:
                packet = send(len(sends))
                sends.append((time.monotonic_ns(), packet))
            except OSError as exc:
                errors.append(exc)
                return
            stopped.wait(0.002)
    trace = directory / "route-change.pcap"
    observer = capture(trace, interface)
    sender = threading.Thread(target=traffic)
    added = False
    args = ("-inet", "-host", V4, "192.168.247.2", "-ifp", interface)
    connected_samples = []
    revoked = threading.Event()
    def sample():
        while not stopped.is_set():
            before = time.monotonic_ns()
            try:
                state = status()
                if not state:
                    raise RuntimeError("missing daemon status during route replacement")
                if state["phase"] != "connected":
                    revoked.set()
                    return
                connected_samples.append(before)
            except Exception as exc:
                errors.append(exc)
                return
    sampler = threading.Thread(target=sample)
    try:
        assert b"listening" in observer.stderr.readline()
        sender.start()
        sampler.start()
        wait(lambda: bool(sends and connected_samples))
        assert route(V4)["interface"].startswith("utun")
        run("sudo", "-n", "/sbin/route", "-n", "add", *args)
        added = True
        assert route(V4)["interface"] == interface
        assert revoked.wait(8), "route replacement did not revoke readiness"
        stopped.set()
        sender.join(2)
        assert not sender.is_alive() and not errors
        control = send(0xffffffff)
        transcript(f"received UDP AF_INET {control.hex()} 192.168.247.1")
    finally:
        stopped.set()
        if sampler.ident is not None:
            sampler.join(2)
        if sender.ident is not None:
            sender.join(2)
        try:
            if added:
                run("sudo", "-n", "/sbin/route", "-n", "delete", *args)
        finally:
            stop_capture(observer)
    packets = subprocess.check_output(["/usr/sbin/tcpdump", "-r", str(trace), "-w", "-",
                                      f"udp and dst host {V4} and dst port 40771"], timeout=4)
    assert control in packets, "physical capture missed the direct positive control"
    prior = [packet for sent, packet in sends if sent <= connected_samples[-1]]
    direct = sum(packet in packets for packet in prior)
    print(f"route replacement: {len(connected_samples)} ready samples, {len(prior)} sends "
          f"before last confirmed readiness, {direct} direct, positive control captured", flush=True)
    return direct


def profile_environment(directory):
    engine = os.environ.get("MOTH_RIG_ENGINE_DIR", os.environ["RUNNER_TEMP"])
    path = engine + ":" + os.environ["PATH"]
    if engine.endswith("/opt/moth-xray/bin"):
        path = "/usr/bin:/bin:/usr/sbin:/sbin"
    env = dict(os.environ, PATH=path,
               MOTH_CATALOG_DIR=str(directory / "catalog"), MOTH_RUNTIME_DIR=str(directory / "run"),
               SSL_CERT_FILE=str(Path("fixture-ca.pem").resolve()), TERM="xterm")
    named_profile(env, directory, Path("fixture-leaf.sha256").read_text().strip())
    return env


def proxy_without_helper(directory):
    env = profile_environment(directory)
    with subprocess.Popen([CLI, "__daemon"], env=env) as daemon:
        def cli(*args):
            return subprocess.run([CLI, *args], env=env, capture_output=True, timeout=35)
        try:
            wait(lambda: cli("status", "--json").returncode == 0)
            cli("up", "lab").check_returncode()
            status = json.loads(cli("status", "--json").stdout)
            assert status["phase"] == "connected" and not status.get("tunnel")
            cli("down").check_returncode()
        finally:
            daemon.terminate()
            daemon.wait(timeout=15)


def proxy_link(directory, protocol):
    env = profile_environment(directory)
    if protocol == "http":
        import tomllib
        sys.path.insert(0, str(Path(env["GITHUB_WORKSPACE"], "tests/fixtures")))
        from profile_peer import edit_document
        profiles = tomllib.loads((directory / "catalog/profiles-v1.toml").read_text())["profiles"]
        config = json.loads(next(iter(profiles.values()))["config"])
        inbound, = config["inbounds"]
        inbound["protocol"] = "http"
        inbound.pop("settings", None)
        path = directory / "http.json"
        path.write_text(json.dumps(config))
        path.chmod(0o600)
        assert edit_document('[profiles.lab]\nfile=' + json.dumps(str(path)), env, directory, CLI) == 0

    def cli(*args):
        return subprocess.run([CLI, *args], env=env, capture_output=True, timeout=35)

    def request(kind, timeout):
        label = secrets.token_hex(8)
        cmd = ["curl", "-q", "-fs", "--max-time", str(timeout), "--proxy",
               f"{protocol}://127.0.0.1:1080", "--noproxy", "", "--cacert", "fixture-ca.pem",
               "-w", "%{http_code}", f"https://{V4}/{kind}/{label}"]
        return label, subprocess.Popen(cmd, stdout=subprocess.PIPE)

    def delivery():
        label, child = request("probe", 8)
        assert child.communicate(timeout=10)[0] == b"204" and child.returncode == 0
        transcript(f"origin {label} {V4}")

    baseline = snapshot()
    with subprocess.Popen([CLI, "__daemon"], env=env) as daemon:
        try:
            wait(lambda: cli("status", "--json").returncode == 0)
            qmp("set_link", name="peer", up=False)
            both_down()
            cli("up", "lab").check_returncode()
            label, child = request("probe", 3)
            assert child.wait(timeout=5) != 0
            assert label not in Path("peer.log").read_text(errors="replace")
            qmp("set_link", name="peer", up=True)
            delivery()
            label, child = request("pending", 3)
            transcript(f"origin {label} {V4}")
            qmp("set_link", name="peer", up=False)
            assert child.wait(timeout=5) == 28
            both_down()
            qmp("set_link", name="peer", up=True)
            delivery()
            assert json.loads(cli("status", "--json").stdout)["phase"] == "connected"
            cli("down").check_returncode()
        finally:
            qmp("set_link", name="peer", up=True)
            daemon.terminate()
            daemon.wait(timeout=15)
    wait(lambda: snapshot() == baseline)
    exchanges(False, protocol)
    print(protocol, "link loss at startup and pending request, restored delivery and inventory", flush=True)


def competing_clients(env, cli, status):
    sys.path.insert(0, str(Path(os.environ["GITHUB_WORKSPACE"]) / "tests/fixtures"))
    from verification_workflow import Terminal

    serving = status()
    dashboard = Terminal(CLI, [], env)
    try:
        dashboard.expect(b"moth tunnel down")
        dashboard.send(b"d")
        dashboard.expect(b"Use moth tunnel down")
        for args in (("down",), ("up", "lab")):
            assert cli(*args, check=False).returncode == 1
        menu = subprocess.run([CLI, "__menu"], env=env, input='{"version":1,"action":"refresh"}\n',
                              capture_output=True, text=True, check=True, timeout=8)
        view = json.loads(menu.stdout)
        assert view["state"] == "Connected" and not view["disconnect"] and not view["selectable"]
        dashboard.send(b"q")
        assert dashboard.child.wait(timeout=5) == 0
    finally:
        dashboard.close()
    current = status()
    assert current["tunnel"] and current["phase"] == "connected"
    assert current["generation"] == serving["generation"]
    print("proxy commands denied, tunnel guidance and menu controls verified", flush=True)


def peer_event(action, token, expected):
    packet = action + token
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as client:
        client.sendto(packet, (PEER, 40771))
    transcript(f"{expected} {packet.hex()}", 10)


def trial(directory, scenario):
    env = profile_environment(directory)
    interface = route(PEER)["interface"]
    baseline = snapshot()
    control_trace = directory / "disconnected.pcap"
    control = capture(control_trace, interface)
    try:
        assert b"listening" in control.stderr.readline()
        exchanges(False, scenario)
        control_label = experimental_packet()
        transcript(f"received IP253 {control_label} 192.168.247.1")
    finally:
        stop_capture(control)
    assert labelled_packet(control_trace, control_label), "disconnected capture missed the raw packet"
    daemon = subprocess.Popen([CLI, "__daemon"], env=env)
    def cli(*args, check=True):
        return subprocess.run([CLI, *args], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              text=True, timeout=35, check=check)
    def status():
        reply = cli("status", "--json", check=False)
        return json.loads(reply.stdout) if reply.returncode == 0 else {}
    gateway_changed = False
    carrier_removed = False
    wire = Path("wire.if").read_text().strip()
    def gateway(value):
        return run("sudo", "-n", "/sbin/route", "-n", "change", "-inet", "-net",
                   "198.51.100.44/31", value, "-ifp", interface)
    try:
        wait(status)
        if scenario in ("engine", "helper"):
            # Distinguish the retired tunnel from an older same-name failure.
            with socket.socket() as occupied:
                occupied.bind(("127.0.0.1", 1080))
                occupied.listen()
                assert cli("up", "lab", check=False).returncode == 1
                assert "lab · Connect ·" in cli("logs").stdout
        if scenario == "link":
            qmp("set_link", name="peer", up=False)
            both_down()
            attempt = cli("tunnel", "up", "lab", check=False)
            assert attempt.returncode == 1
            wait(lambda: (s := status()) and not s.get("tunnel") and not s["outstanding"])
            assert status()["phase"] != "connected"
            qmp("set_link", name="peer", up=True)
            wait(lambda: snapshot() == baseline)
            exchanges(False, scenario, status)
            print("tunnel startup offline: failure, release and restored direct delivery", flush=True)
        finished = threading.Event()
        observed_inventory = []
        def observe_start():
            previous = None
            while not finished.is_set():
                try:
                    path = route(PEER)["interface"]
                    dns = run("/usr/sbin/scutil", "--dns")
                    current = (path, str(DNS) in dns, route(V4)["interface"])
                    if path.startswith("utun"):
                        observed_inventory[:] = [run("/usr/sbin/netstat", "-rn"), dns]
                        scoped = route(PEER, "-inet", "-ifscope", interface, missing_ok=True)
                        observed_inventory.append(scoped)
                    if current != previous:
                        print("observed startup paths and resolver", current, flush=True)
                        previous = current
                except (OSError, subprocess.SubprocessError):
                    pass
                finished.wait(0.1)
        sensor = threading.Thread(target=observe_start)
        sensor.start()
        try:
            up = cli("tunnel", "up", "lab", check=False)
        finally:
            finished.set()
            sensor.join(10)
        if up.returncode and observed_inventory:
            print("last disposable runner kernel and resolver inventory", *observed_inventory, sep="\n", flush=True)
        if up.returncode:
            print(up.stderr, flush=True)
            from ci_commit import trial as commit_trial
            import ipaddress
            commit_trial(dns=ipaddress.ip_address(DNS), peer=PEER)
        assert up.returncode == 0, up.stderr
        assert status()["phase"] == "connected"
        if scenario == "down" and "MOTH_RIG_CLI" not in env:
            competing_clients(env, cli, status)
        trace = directory / "link.pcap"
        observer = capture(trace, interface)
        try:
            assert b"listening" in observer.stderr.readline()
            exchanges(True, scenario, status)
            fresh = secrets.token_hex(16)
            addresses = run(sys.executable, "-c",
                            "import socket,sys; print({x[4][0] for x in socket.getaddrinfo(sys.argv[1], 443)})",
                            fresh + ".moth.test.")
            assert V4 in addresses and V6 in addresses
            for qtype in (1, 28):
                transcript(f"received DNS {fresh} {qtype} {DNS}")
            tun_trace = directory / "tunnel.pcap"
            tun_observer = capture(tun_trace, route(PEER)["interface"], "-c", "1", "ip proto 253")
            try:
                assert b"listening" in tun_observer.stderr.readline()
                challenge = experimental_packet()
                assert tun_observer.wait(timeout=5) == 0
            finally:
                stop_capture(tun_observer)
            assert labelled_packet(tun_trace, challenge), "unsupported packet did not enter the tunnel"
            assert challenge not in Path("peer.log").read_text(errors="replace"), "unsupported packet reached peer"
            if scenario.startswith("remote-"):
                token = secrets.token_bytes(8)
                action = b"MOTHSTOP" if scenario == "remote-stop" else b"MOTHHOLD"
                peer_event(action, token, "offline origin-204")
                # The guest origin is still reachable locally. Check a fresh
                # application datagram while the Mac still owns the tunnel.
                assert status().get("tunnel")
                missed = secrets.token_bytes(16)
                with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
                    probe.sendto(missed, (PEER, 40771))
                print(scenario, "guest confirmed outage and origin 204", flush=True)
            if scenario == "stall":
                pid = int(run("pgrep", "-x", "xray").strip())
                os.kill(pid, signal.SIGSTOP)
                assert status()["phase"] == "connected"
                failed = []
                for family, address in [(socket.AF_INET, PEER), (socket.AF_INET6, DNS)]:
                    with socket.socket(family, socket.SOCK_DGRAM) as client:
                        client.settimeout(0.3)
                        nonce = secrets.token_bytes(16)
                        client.sendto(nonce, (address, 40771))
                        try:
                            client.recv(128)
                        except TimeoutError:
                            failed.append(nonce.hex())
                        else:
                            raise AssertionError("traffic bypassed the stopped packet engine")
                assert len(failed) == 2 and status()["phase"] == "connected"
                log = Path("peer.log").read_text(errors="replace")
                assert all(nonce not in log for nonce in failed)
                print("no direct fallback after packet engine stopped", failed, flush=True)
        finally:
            stop_capture(observer)
        assert_capture(trace)
        if scenario == "worker":
            worker = int(run("pgrep", "-P", str(daemon.pid)))
            engine = int(run("pgrep", "-P", str(worker), "-x", "xray"))
            assert "__tunnel-worker" in run("ps", "-p", str(worker), "-o", "command=")
            other = dict(env, MOTH_RUNTIME_DIR=str(directory / "second"))
            refused = subprocess.run([CLI, "tunnel", "down"], env=other,
                                     capture_output=True, text=True, timeout=10)
            assert refused.returncode == 1 and "Cannot confirm tunnel release" in refused.stderr
            assert status()["phase"] == "connected"
            exchanges(True, scenario, status)
            print("second runtime refused, original session verified", flush=True)
            os.kill(worker, signal.SIGKILL)
        elif scenario == "daemon":
            worker = int(run("pgrep", "-P", str(daemon.pid)))
            engine = int(run("pgrep", "-P", str(worker), "-x", "xray"))
            endpoint = directory / "run/control.sock"
            inode = endpoint.stat().st_ino
            daemon.kill()
            daemon.wait(timeout=5)
            unavailable = cli("status", "--json", check=False)
            assert unavailable.returncode != 0 and not unavailable.stdout
            def gone():
                result = subprocess.run(["ps", "-p", f"{worker},{engine}", "-o", "pid="],
                                        capture_output=True, timeout=3)
                return result.returncode == 1 and not result.stdout.strip() and snapshot() == baseline
            wait(gone, 45)
            assert endpoint.stat().st_ino == inode
            exchanges(False, scenario)
            print("daemon loss: control unavailable, worker and engine gone, delivery and inventory restored",
                  flush=True)
            return
        if scenario == "route-replacement":
            direct = route_replacement(directory, interface, status)
        elif scenario == "down":
            cli("tunnel", "down")
        elif scenario == "engine":
            pid = run("pgrep", "-x", "xray").strip()
            os.kill(int(pid), signal.SIGKILL)
        elif scenario == "helper":
            run("sudo", "-n", "launchctl", "kill", "SIGKILL", "system/org.moth.tunnel")
        elif scenario == "gateway":
            gateway("192.168.247.3")
            gateway_changed = True
            rows = [line.split() for line in run("/usr/sbin/netstat", "-rn", "-f", "inet").splitlines()]
            assert any(row[:2] == ["198.51.100.44/31", "192.168.247.3"] and row[3] == interface
                       for row in rows), "new gateway is missing from the physical network route"
            print("observed changed physical next hop during detached session", flush=True)
        elif scenario == "carrier":
            run("sudo", "-n", "/sbin/ifconfig", interface, "-peer")
            carrier_removed = True
            assert "status: inactive" in run("/sbin/ifconfig", interface)
        elif scenario == "link":
            qmp("set_link", name="peer", up=False)
        def released():
            state = status()
            return state and not state.get("tunnel") and not state["outstanding"]
        try:
            wait(released, 8 if carrier_removed else 45)
        except RuntimeError:
            state = status()
            print("release deadline", scenario, {k: state.get(k) for k in ("phase", "failure", "tunnel", "outstanding")}, flush=True)
            print("remaining packet engine", subprocess.run(["pgrep", "-x", "xray"], capture_output=True).returncode == 0, flush=True)
            raise
        if scenario == "worker":
            result = subprocess.run(["ps", "-p", f"{worker},{engine}", "-o", "pid="],
                                    capture_output=True, timeout=3)
            assert result.returncode == 1 and not result.stdout.strip()
            assert "Cleanup complete" in cli("logs").stdout
            print("worker killed, engine gone and generation released", flush=True)
        if scenario == "link":
            qmp("set_link", name="peer", up=True)
        if carrier_removed:
            run("sudo", "-n", "/sbin/ifconfig", interface, "peer", wire)
            carrier_removed = False
        if gateway_changed:
            assert route(PEER)["gateway"] == "192.168.247.3", "helper overwrote the new gateway"
            gateway("192.168.247.2")
            gateway_changed = False
        if scenario.startswith("remote-"):
            assert status()["phase"] != "connected"
            wait(lambda: snapshot() == baseline)
            exchanges(False, scenario, status)
            assert missed.hex() not in Path("peer.log").read_text(errors="replace")
            peer_event(b"MOTHBACK", token, "restored")
            assert released() and status()["phase"] != "connected"
            cli("tunnel", "up", "lab")
            assert status()["phase"] == "connected"
            exchanges(True, scenario, status)
            assert missed.hex() not in Path("peer.log").read_text(errors="replace")
            print(scenario, "no late label, explicit restart and fresh dual-stack receipts", flush=True)
        if scenario in ("engine", "helper"):
            latest = cli("logs").stdout
            assert latest.startswith("lab · Tunnel ·") and "System tunnel ready" in latest
            assert "Cleanup complete" in latest
            assert any(message in latest for message in (
                "Xray stopped unexpectedly", "Lost the tunnel helper connection",
                "Could not verify dual-stack forwarding"))
            print(f"{scenario}: latest tunnel failure and cleanup retained", flush=True)
        cli("tunnel", "down")
        wait(lambda: snapshot() == baseline)
        exchanges(False, scenario, status)
        if scenario == "route-replacement":
            print("route replacement: ordinary delivery and baseline inventory restored", flush=True)
            assert direct == 0, "direct datagram preceded a confirmed connected status"
        print(f"{scenario}: detached CLI, forwarding, capture and restoration verified", flush=True)
    finally:
        if carrier_removed:
            run("sudo", "-n", "/sbin/ifconfig", interface, "peer", wire)
        if gateway_changed:
            gateway("192.168.247.2")
        if scenario == "link":
            qmp("set_link", name="peer", up=True)
        if daemon.poll() is None:
            cli("tunnel", "down", check=False)
            daemon.terminate()
        daemon.wait(timeout=15)


if __name__ == "__main__":
    assert os.environ.get("GITHUB_ACTIONS") == "true" and os.geteuid() != 0
    package = "MOTH_RIG_CLI" in os.environ
    if package:
        with tempfile.TemporaryDirectory(dir="/private/tmp") as tmp:
            proxy_without_helper(Path(tmp))
    run(CLI, "tunnel", "setup")
    try:
        if not package:
            # Interrupt removal immediately after the privileged drain acknowledgement.
            run("sudo", "-n", sys.executable, "-c", """
import socket
with socket.socket(socket.AF_UNIX) as s:
    s.settimeout(4)
    s.connect('/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock')
    s.sendall(b'Q')
    assert s.recv(1) == b'+'
""")
            def admission():
                with socket.socket(socket.AF_UNIX) as client:
                    client.settimeout(3)
                    client.connect("/Library/PrivilegedHelperTools/org.moth.tunnel/control.sock")
                    client.sendall(b"A")
                    return client.recv(1)
            assert admission() == b"-"
            run(CLI, "tunnel", "setup")
            assert admission() == b"+"
            print("same-build setup restored admission after interrupted removal", flush=True)
        # Routed destinations avoid macOS local-network permission on an
        # unattended runner. The less-specific baseline routes stay in place
        # during the trial, independently of the generation's utun host routes.
        changes = [("-inet", PEER, "198.51.100.44/31", "192.168.247.2"),
                   ("-inet6", DNS + "/128", "2001:db8:4077::44/127", "fd77:6d6f:7468:11::2")]
        with contextlib.ExitStack() as cleanup:
            for family, host, baseline_net, gateway in changes:
                def change(verb, network, family=family, gateway=gateway):
                    run("sudo", "-n", "/sbin/route", "-n", verb, family, *(["-host"] if network == PEER else []), network, gateway)
                change("add", baseline_net)
                cleanup.callback(change, "delete", baseline_net)
                change("delete", host)
                cleanup.callback(change, "add", host)
                observed = route(host.split("/")[0], family)
                assert "HOST" not in observed["flags"], observed
            cases = ("down",)
            if not package:
                characterize_host_routes()
                cases += ("worker", "remote-stop", "remote-stall", "engine", "helper", "daemon", "stall", "link", "gateway", "carrier")
                # Each insertion starts with fresh ownership, labels and baseline inventory.
                cases += ("route-replacement",) * 3
            for case in cases:
                with tempfile.TemporaryDirectory(dir="/private/tmp") as tmp:
                    trial(Path(tmp), case)
            if not package:
                for protocol in ("socks5h", "http"):
                    with tempfile.TemporaryDirectory(dir="/private/tmp") as tmp:
                        proxy_link(Path(tmp), protocol)
    finally:
        run(CLI, "tunnel", "uninstall")
