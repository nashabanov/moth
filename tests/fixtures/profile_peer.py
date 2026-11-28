"""Run the imported client against local Xray peers using ephemeral credentials."""
import contextlib
import hashlib
import http.server
import json
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import uuid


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


def roundtrip(mode, root, origin, key, cert):
    import tomllib

    socks, remote = port(), port()
    user = {"id": str(uuid.uuid4())}
    stream = {"network": "raw", "security": "tls"}
    query = "security=tls&sni=localhost&pcs=" + hashlib.sha256(
        ssl.PEM_cert_to_DER_cert(cert.read_text())).hexdigest()
    stream["tlsSettings"] = {"certificates": [{"certificateFile": str(cert), "keyFile": str(key)}]}
    with contextlib.ExitStack() as stack:
        if mode == "xhttp":
            query += "&type=xhttp&host=localhost&path=%2Ffixture&mode=packet-up"
            stream.update(network="xhttp", xhttpSettings={"host": "localhost", "path": "/fixture", "mode": "packet-up"})
        if mode in ("reality", "vision"):
            keys = subprocess.check_output(["xray", "x25519"], text=True).splitlines()
            private, public = (s.split(": ", 1)[1] for s in keys[:2])
            target = port()
            camouflage = stack.enter_context(process("openssl", "s_server", "-accept", f"127.0.0.1:{target}",
                                                      "-key", key, "-cert", cert, "-tls1_3", "-alpn", "h2", "-www"))
            wait_port(target, camouflage)
            stream = {"network": "raw", "security": "reality", "realitySettings": {
                "target": f"127.0.0.1:{target}", "serverNames": ["localhost"], "privateKey": private,
                "shortIds": ["ab"]}}
            query = f"security=reality&sni=localhost&sid=ab&pbk={public}"
            if mode == "vision":
                user["flow"] = "xtls-rprx-vision"
                query += "&flow=xtls-rprx-vision"
        link = f"vless://{user['id']}@127.0.0.1:{remote}?{query}"
        env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"))
        pid = subprocess.check_output([sys.argv[1], "profile", "import", "--stdin", "--name", "Fixture"],
                                      input=link, text=True, env=env).strip()
        config = json.loads(tomllib.loads((root / "catalog/catalog.toml").read_text())["profiles"][pid]["config"])
        client = root / "client.json"
        client.write_text(json.dumps(config))
        subprocess.run(["xray", "run", "-test", "-config", client], check=True, capture_output=True)
        config["inbounds"][0]["port"] = socks
        client.write_text(json.dumps(config))
        server = root / "server.json"
        server.write_text(json.dumps({"inbounds": [{"listen": "127.0.0.1", "port": remote, "protocol": "vless",
            "settings": {"clients": [user], "decryption": "none"}, "streamSettings": stream}],
            "outbounds": [{"protocol": "freedom", "settings": {"finalRules": [{"action": "allow", "ip": ["127.0.0.1"], "port": str(origin)}]}}]}))
        peer = stack.enter_context(process("xray", "run", "-config", server))
        wait_port(remote, peer)
        engine = stack.enter_context(process("xray", "run", "-config", client))
        wait_port(socks, engine)
        with socket.create_connection(("127.0.0.1", socks), timeout=2) as probe:
            probe.sendall(bytes([5, 1, 0]))
            assert probe.makefile("rb").read(2) == bytes([5, 0])
        reply = subprocess.check_output(["curl", "-fsS", "--max-time", "8", "--noproxy", "",
            "--socks5-hostname", f"127.0.0.1:{socks}", f"http://127.0.0.1:{origin}/"], stderr=subprocess.PIPE)
        assert reply == b"moth-peer"
    for number in (remote, socks):
        with socket.socket() as sock:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            sock.bind(("127.0.0.1", number))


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
            for mode in ("tls", "reality", "vision", "xhttp"):
                roundtrip(mode, root, origin.server_port, key, cert)
                print(f"{mode}: Xray 26.11.9 validated, SOCKS ready, proxied request verified, listeners released")
        finally:
            origin.shutdown()
