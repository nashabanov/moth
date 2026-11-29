"""Run the imported client against local Xray peers using ephemeral credentials."""
import contextlib
import hashlib
import http.server
import json
import os
import pty
import shlex
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from urllib.parse import quote, urlencode


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def wait_port(number, child):
    deadline = time.monotonic() + 4
    while time.monotonic() < deadline and child.poll() is None:
        try:
            with socket.create_connection(("127.0.0.1", number), timeout=.1):
                return
        except OSError:
            time.sleep(.03)
    raise RuntimeError("fixture listener failed")


@contextlib.contextmanager
def process(*args):
    with subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=subprocess.DEVNULL) as child:
        try:
            yield child
        finally:
            child.terminate()
            try:
                child.wait(2)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def certificate(root):
    key, cert = root / "key.pem", root / "cert.pem"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-days", "1", "-keyout", key, "-out", cert, "-subj", "/CN=localhost",
                    "-addext", "subjectAltName=DNS:localhost,IP:127.0.0.1",
                    "-addext", "basicConstraints=critical,CA:FALSE"],
                   check=True, capture_output=True)
    return key, cert


def validate_config(config, rejected_with=None):
    result = subprocess.run(["xray", "run", "-test", "-config", config],
                            capture_output=True, timeout=5)
    if rejected_with:
        assert result.returncode != 0, "Xray accepted an unsupported transport"
        assert rejected_with in result.stdout + result.stderr, "unexpected Xray rejection"
    else:
        assert result.returncode == 0, "Xray rejected a supported config"


def edit_link(link, env, root):
    editor = root / "editor.py"
    editor.write_text("import os, pathlib, sys\npathlib.Path(sys.argv[1]).write_text(os.environ['TEST_DOCUMENT'])\n")
    document = "[profiles.Fixture]\nurl=" + json.dumps(link) + "\n"
    master, slave = pty.openpty()
    try:
        with subprocess.Popen([sys.argv[1], "edit"], stdin=slave, stdout=slave,
                              stderr=subprocess.PIPE, text=True, env=dict(env, TERM="xterm",
                              VISUAL=shlex.join([sys.executable, str(editor)]), TEST_DOCUMENT=document)) as child:
            os.write(master, b"n\n")
            _, diagnostic = child.communicate(timeout=10)
            assert link not in diagnostic
            return child.returncode
    finally:
        os.close(master)
        os.close(slave)


def rejected_transports(config, link, env, root):
    catalog = root / "catalog/profiles-v1.toml"
    before = catalog.read_bytes()
    for network, reason in (
        ("ws", b"REALITY only supports"),
        ("httpupgrade", b"REALITY only supports"),
        ("http", b"removed"),
        ("quic", b"removed"),
    ):
        config["outbounds"][0]["streamSettings"]["network"] = network
        rejected = root / "rejected.json"
        rejected.write_text(json.dumps(config))
        validate_config(rejected, reason)
        assert edit_link(link.replace("type=raw", f"type={network}"), env, root) != 0
        assert catalog.read_bytes() == before


def roundtrip(protocol, network, security, mode, flow, root, origin, key, cert):
    import tomllib

    socks, remote = port(), port()
    while remote == socks:
        remote = port()
    if protocol == "vless":
        credential = str(uuid.uuid4())
        user = {"id": credential}
        settings = {"clients": [user], "decryption": "none"}
    else:
        credential = f"{uuid.uuid4()}@:/+"
        user = {"password": credential}
        settings = {"clients": [user]}
    if flow:
        user["flow"] = flow
    stream = {"network": network, "security": security}
    query = {"type": network, "sni": "localhost", "security": security}
    if flow:
        query["flow"] = flow

    with contextlib.ExitStack() as stack:
        if security == "tls":
            query["pcs"] = hashlib.sha256(
                ssl.PEM_cert_to_DER_cert(cert.read_text())).hexdigest()
            alpn = "http/1.1" if network in ("ws", "httpupgrade") else "h2"
            query["alpn"] = alpn
            stream["tlsSettings"] = {
                "alpn": [alpn],
                "certificates": [{"certificateFile": str(cert), "keyFile": str(key)}],
            }
        else:
            keys = subprocess.check_output(["xray", "x25519"], text=True, timeout=5).splitlines()
            private, public = (line.split(": ", 1)[1] for line in keys[:2])
            target = port()
            while target in (socks, remote):
                target = port()
            camouflage = stack.enter_context(process(
                "openssl", "s_server", "-accept", f"127.0.0.1:{target}",
                "-key", key, "-cert", cert, "-tls1_3", "-alpn", "h2", "-www",
            ))
            wait_port(target, camouflage)
            stream["realitySettings"] = {
                "target": f"127.0.0.1:{target}", "serverNames": ["localhost"],
                "privateKey": private, "shortIds": ["ab"],
            }
            query.update(sid="ab", pbk=public, fp="chrome", spx="/fixture")
        if network in ("ws", "httpupgrade", "xhttp"):
            query.update(host="localhost", path="/fixture")
            stream[f"{network}Settings"] = {"host": "localhost", "path": "/fixture"}
        if network == "xhttp":
            query["mode"] = mode
            stream["xhttpSettings"]["mode"] = mode
        if network == "grpc":
            query.update(serviceName="fixture/echo", authority="localhost")
            stream["grpcSettings"] = {"serviceName": "fixture/echo"}

        link = f"{protocol}://{quote(credential, safe='')}@127.0.0.1:{remote}?{urlencode(query, quote_via=quote)}"
        env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"))
        assert edit_link(link, env, root) == 0, "Moth rejected the fixture link"
        client = root / "client.json"
        catalog = tomllib.loads((root / "catalog/profiles-v1.toml").read_text())
        generated = next(iter(catalog["profiles"].values()))["config"]
        client.write_text(generated)
        validate_config(client)
        config = json.loads(generated)
        config["inbounds"][0]["port"] = socks
        client.write_text(json.dumps(config))
        validate_config(client)
        if network == "raw" and security == "reality" and flow is None:
            rejected_transports(config, link, env, root)
        server = root / "server.json"
        server.write_text(json.dumps({
            "inbounds": [{"listen": "127.0.0.1", "port": remote, "protocol": protocol,
                          "settings": settings, "streamSettings": stream}],
            "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [
                {"action": "allow", "ip": ["127.0.0.1"], "port": str(origin)},
            ]}}],
        }))
        validate_config(server)
        peer = stack.enter_context(process("xray", "run", "-config", server))
        wait_port(remote, peer)
        engine = stack.enter_context(process("xray", "run", "-config", client))
        wait_port(socks, engine)
        with socket.create_connection(("127.0.0.1", socks), timeout=2) as probe:
            probe.sendall(bytes([5, 1, 0]))
            assert probe.makefile("rb").read(2) == bytes([5, 0])
        reply = subprocess.run(
            ["curl", "-fsS", "--max-time", "8", "--noproxy", "",
             "--socks5-hostname", f"127.0.0.1:{socks}", f"http://127.0.0.1:{origin}/"],
            capture_output=True, timeout=10,
        )
        assert reply.returncode == 0 and reply.stdout == b"moth-peer", "forwarding failed"

    released = [remote, socks]
    if security == "reality":
        released.append(target)
    for number in released:
        with socket.socket() as sock:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            sock.bind(("127.0.0.1", number))


def cases():
    for protocol in ("vless", "trojan"):
        for network, securities in [
            ("raw", ("tls", "reality")), ("ws", ("tls",)), ("httpupgrade", ("tls",)),
            ("grpc", ("tls",)), ("xhttp", ("tls", "reality")),
        ]:
            modes = ("auto", "packet-up", "stream-up", "stream-one") if network == "xhttp" else (None,)
            flows = (None, "xtls-rprx-vision") if network == "raw" and protocol == "vless" else (None,)
            for security in securities:
                for mode in modes:
                    for flow in flows:
                        yield protocol, network, security, mode, flow


class Origin(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"moth-peer")

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    assert subprocess.check_output(["xray", "version"]).split()[:2] == [b"Xray", b"26.11.9"]
    with tempfile.TemporaryDirectory() as directory, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin) as origin:
        threading.Thread(target=origin.serve_forever, daemon=True).start()
        root = Path(directory)
        key, cert = certificate(root)
        try:
            for case in cases():
                name = "/".join(part for part in case if part)
                try:
                    roundtrip(*case, root, origin.server_port, key, cert)
                except Exception as error:
                    raise RuntimeError(f"{name}: fixture failed") from error
                print(f"{name}: Xray 26.11.9 validated, SOCKS ready, forwarded HTTP, listeners released", flush=True)
        finally:
            origin.shutdown()
