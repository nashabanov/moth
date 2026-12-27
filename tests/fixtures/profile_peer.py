"""Run the imported client against local Xray peers using ephemeral credentials."""
import concurrent.futures
import contextlib
import hashlib
import http.server
import json
import os
import pty
import shlex
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from pathlib import Path
from typing import ClassVar
from urllib.parse import quote, urlencode

sys.dont_write_bytecode = True


def port(kind=socket.SOCK_STREAM):
    with socket.socket(type=kind) as sock:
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
def process(*args, env=None):
    with subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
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
    subprocess.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-keyout",
            key,
            "-out",
            cert,
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=DNS:localhost,IP:127.0.0.1",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
        ],
        check=True,
        capture_output=True,
    )
    return key, cert


def certificate_chain(root, key):
    """Issue a leaf and present its CA so Xray can pin the CA and check DNS names."""

    def openssl(*args):
        subprocess.run(["openssl", *args], capture_output=True, check=True, timeout=10)

    ca, ca_key, csr = (root / name for name in ("matrix-ca.pem", "matrix-ca.key", "matrix.csr"))
    openssl(
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-days",
        "1",
        "-keyout",
        ca_key,
        "-out",
        ca,
        "-subj",
        "/CN=Matrix CA",
        "-addext",
        "basicConstraints=critical,CA:TRUE",
    )
    openssl("req", "-new", "-key", key, "-out", csr, "-subj", "/CN=localhost")
    ext = root / "leaf.ext"
    ext.write_text(
        "basicConstraints=critical,CA:FALSE\nsubjectAltName=DNS:localhost,DNS:outer.example.invalid\n"
    )
    leaf = root / "matrix-leaf.pem"
    openssl(
        "x509",
        "-req",
        "-in",
        csr,
        "-CA",
        ca,
        "-CAkey",
        ca_key,
        "-CAcreateserial",
        "-days",
        "1",
        "-out",
        leaf,
        "-extfile",
        ext,
    )
    chain = root / "matrix-chain.pem"
    chain.write_text(leaf.read_text() + ca.read_text())
    return chain, hashlib.sha256(ssl.PEM_cert_to_DER_cert(ca.read_text())).hexdigest()


def validate_config(config, rejected_with=None):
    result = subprocess.run(["xray", "run", "-test", "-config", config], capture_output=True, timeout=5, check=False)
    if rejected_with:
        assert result.returncode != 0, "Xray accepted an unsupported transport"
        assert rejected_with in result.stdout + result.stderr, "unexpected Xray rejection"
    else:
        assert result.returncode == 0, "Xray rejected a supported config"


def edit_link(link, env, root):
    return edit_document("[profiles.Fixture]\nurl=" + json.dumps(link) + "\n", env, root)


def edit_document(document, env, root, publisher=None):
    editor = root / "editor.py"
    editor.write_text(
        "import os, pathlib, sys\npathlib.Path(sys.argv[1]).write_text(os.environ['TEST_DOCUMENT'])\n"
    )
    master, slave = pty.openpty()
    try:
        with subprocess.Popen(
            [publisher or sys.argv[1], "edit"],
            stdin=slave,
            stdout=slave,
            stderr=subprocess.PIPE,
            text=True,
            env=dict(
                env, TERM="xterm", VISUAL=shlex.join([sys.executable, str(editor)]), TEST_DOCUMENT=document
            ),
        ) as child:
            os.write(master, b"n\n")
            _, diagnostic = child.communicate(timeout=10)
            assert "matrix-secret" not in diagnostic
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


def encryption_pair():
    import re

    output = subprocess.check_output(["xray", "vlessenc"], text=True, timeout=5)
    return [json.loads(value) for value in re.findall(r'"(?:decryption|encryption)": (".*")', output)]


def signed_pair():
    lines = subprocess.check_output(["xray", "mldsa65"], text=True, timeout=5).splitlines()
    return [line.split(": ", 1)[1] for line in lines]


def ech_pair():
    lines = subprocess.check_output(
        ["xray", "tls", "ech", "--serverName", "outer.example.invalid"], text=True, timeout=5
    ).splitlines()
    return lines[1], lines[3]


def curl_proxy(socks, origin, seconds):
    ticket = uuid.uuid4().hex
    result = subprocess.run(
        [
            "curl",
            "-fsS",
            "--max-time",
            str(seconds),
            "--noproxy",
            "",
            "--socks5-hostname",
            f"127.0.0.1:{socks}",
            f"http://127.0.0.1:{origin}/{ticket}",
        ],
        capture_output=True,
        timeout=seconds + 2,
        check=False,
    )
    with Origin.lock:
        assert (ticket in Origin.receipts) == (result.returncode == 0), (
            f"origin received={ticket in Origin.receipts}, curl exit={result.returncode}, bytes={len(result.stdout)}"
        )
        Origin.receipts.discard(ticket)
    return result


def confirm_pinned_profile(root, client, env, socks, origin, network, publisher=None):
    import tomllib

    # Pin a private local JSON copy with the ephemeral listener. A rejected edit
    # must preserve the previous publication even after the source disappears.
    client.chmod(0o600)
    doc = "[profiles.Fixture]\nfile=" + json.dumps(str(client)) + "\n"
    assert edit_document(doc, env, root, publisher) == 0
    catalog_file = root / "catalog/profiles-v1.toml"
    saved = catalog_file.read_bytes()
    profiles = tomllib.loads(saved.decode())["profiles"]
    [(profile_id, profile)] = profiles.items()
    assert profile["config"].encode() == client.read_bytes()

    for invalid in ("type=ws&ed=1&path=%2F%3Fed%3D1", "type=xhttp&extra=%7B%22unexpected%22%3A1%7D"):
        bad = doc + "[profiles.Bad]\nurl='trojan://matrix-secret@localhost:443?" + invalid + "'\n"
        assert edit_document(bad, env, root) != 0 and catalog_file.read_bytes() == saved
    client.unlink()
    from verification_workflow import process_with_env

    named_env = dict(env, MOTH_RUNTIME_DIR=str(root / "run"))

    def cli(*args):
        return subprocess.run(
            [sys.argv[1], *args], env=named_env, capture_output=True, timeout=12, check=True
        )

    with process_with_env(sys.argv[1], named_env):
        cli("up", "Fixture")
        state = json.loads(cli("status", "--json").stdout)
        assert state["identity"]["outbound"]["transport"] == network
        assert state["profile"] == {"id": profile_id, "revision": profile["revision"]}
        assert curl_proxy(socks, origin, 4).stdout == b"moth-peer"
        cli("down")


def roundtrip(protocol, network, security, mode, flow, root, origin, key, cert, variant=None):
    import tomllib

    kind = socket.SOCK_DGRAM if network == "kcp" else socket.SOCK_STREAM
    socks, remote = port(), port(kind)
    while remote == socks:
        remote = port(kind)
    if protocol == "vless":
        credential = str(uuid.uuid4())
        user = {"id": credential}
        settings = {"clients": [user], "decryption": "none"}
    else:
        credential = f"{uuid.uuid4()}@:/+"
        user = {"password": credential}
        settings = {"clients": [user]}
    if flow:
        user["flow"] = "xtls-rprx-vision"
    stream = {"network": network, "security": security}
    query = {"type": network, "security": security}
    if security != "none":
        query["sni"] = "localhost"
    if flow:
        query["flow"] = flow

    with contextlib.ExitStack() as stack:
        if security == "tls":
            query["pcs"] = hashlib.sha256(ssl.PEM_cert_to_DER_cert(cert.read_text())).hexdigest()
            alpn = "http/1.1" if network in ("ws", "httpupgrade") else "h2"
            query["alpn"] = alpn
            stream["tlsSettings"] = {
                "alpn": [alpn],
                "certificates": [{"certificateFile": str(cert), "keyFile": str(key)}],
            }
        elif security == "reality":
            keys = subprocess.check_output(["xray", "x25519"], text=True, timeout=5).splitlines()
            private, public = (line.split(": ", 1)[1] for line in keys[:2])
            target = port()
            while target in (socks, remote):
                target = port()
            cover_cert = cert
            if variant == "pqv":
                # REALITY needs a target Certificate flight large enough for an ML-DSA signature.
                cover_cert = root / "cover.pem"
                sans = ",".join(["DNS:localhost"] + [f"DNS:cover-{i}.example.invalid" for i in range(240)])
                subprocess.run(
                    [
                        "openssl",
                        "req",
                        "-x509",
                        "-new",
                        "-key",
                        key,
                        "-out",
                        cover_cert,
                        "-days",
                        "1",
                        "-subj",
                        "/CN=localhost",
                        "-addext",
                        f"subjectAltName={sans}",
                    ],
                    check=True,
                    capture_output=True,
                )
            camouflage = stack.enter_context(
                process(
                    "openssl",
                    "s_server",
                    "-accept",
                    f"127.0.0.1:{target}",
                    "-key",
                    key,
                    "-cert",
                    cover_cert,
                    "-tls1_3",
                    "-alpn",
                    "h2",
                    "-www",
                )
            )
            wait_port(target, camouflage)
            stream["realitySettings"] = {
                "target": f"127.0.0.1:{target}",
                "serverNames": ["localhost"],
                "privateKey": private,
                "shortIds": ["ab"],
            }
            query.update(sid="ab", pbk=public, fp="chrome", spx="/fixture")
        if network in ("ws", "httpupgrade", "xhttp"):
            query.update(host="localhost", path="/fixture")
            stream[f"{network}Settings"] = {"host": "localhost", "path": "/fixture"}
        if network == "xhttp":
            query["mode"] = mode
            stream["xhttpSettings"]["mode"] = mode
        if network == "kcp":
            query.update(mtu="1350", tti="30")
            stream["kcpSettings"] = {"mtu": 1350, "tti": 30}
        if network == "grpc":
            query.update(serviceName="fixture/echo", authority="localhost")
            stream["grpcSettings"] = {"serviceName": "fixture/echo"}
            if mode == "gun" and security == "reality":
                stream["grpcSettings"] = {}
                if protocol == "trojan":
                    query.update(serviceName="", fp="safari")
                else:
                    del query["serviceName"]
            if mode:
                query["mode"] = mode
                stream["grpcSettings"]["multiMode"] = mode == "multi"

        destination = remote
        observations = []
        relay_ports = []

        def relay(kind):
            listener = port()
            record = root / f"relay-{listener}.jsonl"
            record.write_text("")
            child = stack.enter_context(
                process(
                    "node",
                    Path(__file__).with_name("matrix_relay.mjs"),
                    kind,
                    str(listener),
                    str(remote),
                    str(key),
                    str(cert),
                    str(record),
                )
            )
            wait_port(listener, child)
            observations.append(record)
            relay_ports.append(listener)
            return listener

        if variant and variant.startswith("fp-"):
            query["fp"] = variant.removeprefix("fp-")
            destination = relay("fingerprint")
            stream["tlsSettings"]["alpn"] = ["h2", "http/1.1"]
        if variant in ("identity", "encryption", "post-quantum"):
            credential = "fixture@雪"
            user["id"] = credential
            if variant != "identity":
                keys = encryption_pair()
                offset = 2 if variant == "post-quantum" else 0
                settings["decryption"], query["encryption"] = keys[offset : offset + 2]
        if variant == "pqv":
            seed, query["pqv"] = signed_pair()
            stream["realitySettings"]["mldsa65Seed"] = seed
        if variant == "ech":
            query["ech"], stream["tlsSettings"]["echServerKeys"] = ech_pair()
        if variant == "cert-name":
            chain, query["pcs"] = certificate_chain(root, key)
            stream["tlsSettings"]["certificates"][0]["certificateFile"] = str(chain)
            query.update(vcn="localhost", sni="origin.invalid", fp="unsafe", alpn="fixture,http/1.1")
            stream["tlsSettings"]["alpn"] = ["fixture"]
        if variant == "raw-header":
            destination = relay("http")
            stream["security"] = "none"
            del stream["tlsSettings"]
            query.update(headerType="http", host="localhost", path="/matrix")
            stream["rawSettings"] = {
                "header": {
                    "type": "http",
                    "request": {"path": ["/matrix"], "headers": {"Host": ["localhost"]}},
                }
            }
        if variant in ("salamander", "mkcp-legacy", "sudoku"):
            options = {"password": "fixture-mask"} if variant != "mkcp-legacy" else {"value": "fixture-mask"}
            mask = {"udp" if network == "kcp" else "tcp": [{"type": variant, "settings": options}]}
            mask.update(quicParams=None)
            mask["tcp" if network == "kcp" else "udp"] = None
            query["fm"] = json.dumps(mask)
            stream["finalmask"] = mask
        if variant == "extra":
            query["extra"] = json.dumps(
                {
                    "headers": {"X-Matrix": "fixture"},
                    "xPaddingBytes": "128-256",
                    "scMaxEachPostBytes": "8192-16384",
                    "scMinPostsIntervalMs": 5,
                    "xmux": {"maxConnections": 2},
                }
            )
        if variant in ("ws-path", "ws-fields", "split"):
            destination = relay("http")
            query["alpn"] = "http/1.1"
            stream["security"] = "none"
            del stream["tlsSettings"]
            if variant == "split":
                extra = {
                    "headers": {"X-Matrix": "fixture"},
                    "xPaddingBytes": "128-256",
                    "scMaxEachPostBytes": "8192-16384",
                    "scMinPostsIntervalMs": 5,
                    "xmux": {"maxConnections": 2},
                    "downloadSettings": {
                        "address": "127.0.0.1",
                        "port": relay("http"),
                        "network": "xhttp",
                        "security": "tls",
                        "tlsSettings": {
                            "serverName": "localhost",
                            "pinnedPeerCertSha256": query["pcs"],
                            "alpn": ["http/1.1"],
                        },
                        "xhttpSettings": {"host": "localhost", "path": "/fixture", "mode": "packet-up"},
                    },
                }
                query["extra"] = json.dumps(extra)
            elif variant == "ws-path":
                query["path"] = "/fixture?ed=2048"
            else:
                query.update(ed="2048", eh="Sec-WebSocket-Protocol")
        if variant == "grpc-method":
            query["authority"] = "matrix.invalid"

        link = f"{protocol}://{quote(credential, safe='')}@127.0.0.1:{destination}?{urlencode(query, quote_via=quote)}"
        env = dict(os.environ, MOTH_CATALOG_DIR=str(root / "catalog"))
        assert edit_link(link, env, root) == 0, "Moth rejected the fixture link"
        client = root / "client.json"
        catalog = tomllib.loads((root / "catalog/profiles-v1.toml").read_text())
        generated = next(iter(catalog["profiles"].values()))["config"]
        client.write_text(generated)
        validate_config(client)
        config = json.loads(generated)
        out = config["outbounds"][0]
        assert out["settings"]["id" if protocol == "vless" else "password"] == credential
        if "encryption" in query:
            assert out["settings"]["encryption"] == query["encryption"]
        compiled = out["streamSettings"]
        if query.get("fp"):
            assert (
                compiled["tlsSettings" if security == "tls" else "realitySettings"]["fingerprint"]
                == query["fp"]
            )
        if query.get("headerType") == "http":
            assert compiled["rawSettings"] == stream["rawSettings"]
        if network == "ws":
            expected = "/fixture?ed=2048" if variant in ("ws-fields", "ws-path") else query["path"]
            assert compiled["wsSettings"]["path"] == expected
        if network == "grpc":
            assert compiled["grpcSettings"]["serviceName"] == query.get("serviceName", "")
            assert compiled["grpcSettings"]["authority"] == query["authority"]
        if security == "tls":
            assert compiled["tlsSettings"]["alpn"] == query["alpn"].split(",")
            assert compiled["tlsSettings"]["pinnedPeerCertSha256"] == query["pcs"]
        if flow:
            assert out["settings"]["flow"] == flow
        if network == "kcp":
            assert compiled["kcpSettings"] == stream["kcpSettings"]
        if mode and network == "grpc":
            assert compiled["grpcSettings"]["multiMode"] == (mode == "multi")
        for field, family, name in [
            ("pqv", "realitySettings", "mldsa65Verify"),
            ("vcn", "tlsSettings", "verifyPeerCertByName"),
            ("ech", "tlsSettings", "echConfigList"),
        ]:
            if field in query:
                assert compiled[family][name] == query[field]
        if "fm" in query:
            assert compiled["finalmask"] == json.loads(query["fm"])
        if "extra" in query:
            assert compiled["xhttpSettings"]["extra"] == json.loads(query["extra"])
        config["inbounds"][0]["port"] = socks
        client.write_text(json.dumps(config))
        validate_config(client)
        if network == "raw" and security == "reality" and flow is None and not variant:
            rejected_transports(config, link, env, root)
        server = root / "server.json"
        server.write_text(
            json.dumps(
                {
                    "inbounds": [
                        {
                            "listen": "127.0.0.1",
                            "port": remote,
                            "protocol": protocol,
                            "settings": settings,
                            "streamSettings": stream,
                        }
                    ],
                    "outbounds": [
                        {
                            "protocol": "freedom",
                            "settings": {
                                "finalRules": [
                                    {"action": "allow", "ip": ["127.0.0.1"], "port": str(origin)},
                                ]
                            },
                        }
                    ],
                }
            )
        )
        validate_config(server)
        peer = stack.enter_context(process("xray", "run", "-config", server))
        if network != "kcp":
            wait_port(remote, peer)
        client_env = dict(os.environ, SSL_CERT_FILE=str(cert))
        with process("xray", "run", "-config", client, env=client_env) as engine:
            wait_port(socks, engine)
            with socket.create_connection(("127.0.0.1", socks), timeout=2) as probe:
                probe.sendall(bytes([5, 1, 0]))
                assert probe.makefile("rb").read(2) == bytes([5, 0])
            reply = curl_proxy(socks, origin, 8)
            assert reply.returncode == 0 and reply.stdout == b"moth-peer", "forwarding failed"

        if variant is None and security == "tls":
            if protocol == "vless" and network == "kcp":
                confirm_pinned_profile(root, client, env, socks, origin, network)
            if protocol == "trojan" and network == "raw" and os.environ.get("MOTH_MATRIX_PREVIOUS_BINARY"):
                confirm_pinned_profile(
                    root, client, env, socks, origin, network, os.environ["MOTH_MATRIX_PREVIOUS_BINARY"]
                )

        if variant == "raw-header" or (variant and variant.startswith("fp-")):
            records = [json.loads(s) for s in observations[0].read_text().splitlines()]
            if variant == "raw-header":
                assert any(r["path"] == "/matrix" and r["host"] for r in records)
            else:
                assert any(r["cipher"] > 0 for r in records)

        if variant in ("ws-fields", "ws-path", "split"):
            seen = [[json.loads(s) for s in file.read_text().splitlines()] for file in observations]
            if variant == "split":
                assert any(s["method"] == "POST" and s["marker"] for s in seen[0]), "missing labelled upload"
                assert any(s["method"] == "GET" for s in seen[1]), "missing independent download"
            else:
                assert any(s["path"] == "/fixture" and s["early"] for s in seen[0]), "missing early data"

        if variant in (
            "identity",
            "encryption",
            "post-quantum",
            "pqv",
            "cert-name",
            "grpc-method",
            "salamander",
            "mkcp-legacy",
            "sudoku",
            "ech",
        ):
            if variant == "identity":
                out["settings"]["id"] = "other"
            elif variant in ("encryption", "post-quantum"):
                out["settings"]["encryption"] = encryption_pair()[3 if variant == "post-quantum" else 1]
            elif variant == "pqv":
                compiled["realitySettings"]["mldsa65Verify"] = signed_pair()[1]
            elif variant == "cert-name":
                compiled["tlsSettings"]["verifyPeerCertByName"] = "other.invalid"
            elif variant == "ech":
                compiled["tlsSettings"]["echConfigList"] = ech_pair()[0]
            elif variant == "grpc-method":
                out["settings"]["port"] = relay("grpc")
            else:
                mask_settings = compiled["finalmask"]["udp" if network == "kcp" else "tcp"][0]["settings"]
                mask_settings["value" if variant == "mkcp-legacy" else "password"] = "different"
            client.write_text(json.dumps(config))
            with process("xray", "run", "-config", client, env=client_env) as engine:
                wait_port(socks, engine)
                assert curl_proxy(socks, origin, 3).returncode != 0, "negative control forwarded"
            if variant == "grpc-method":
                seen = [json.loads(s) for s in observations[0].read_text().splitlines()]
                method = "TunMulti" if mode == "multi" else "Tun"
                assert any(
                    s["authority"] == "matrix.invalid" and s["path"].endswith("/" + method) for s in seen
                )

    released = [remote, socks, *relay_ports]
    if security == "reality":
        released.append(target)
    for number in released:
        with socket.socket(type=kind if number == remote else socket.SOCK_STREAM) as sock:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            sock.bind(("127.0.0.1", number))


def cases():
    for protocol in ("vless", "trojan"):
        for network, securities in [
            ("raw", ("tls", "reality", "none")),
            ("ws", ("tls", "none")),
            ("httpupgrade", ("tls", "none")),
            ("grpc", ("tls", "reality", "none")),
            ("xhttp", ("tls", "reality", "none")),
            ("kcp", ("tls", "none")),
        ]:
            modes = ("auto", "packet-up", "stream-up", "stream-one") if network == "xhttp" else (None,)
            flows = (None, "xtls-rprx-vision") if network == "raw" and protocol == "vless" else (None,)
            for security in securities:
                for mode in (None, "gun", "multi") if network == "grpc" else modes:
                    for flow in flows:
                        if not flow or security != "none":
                            yield protocol, network, security, mode, flow


def option_cases():
    for security in ("tls", "reality"):
        yield ("vless", "raw", security, None, "xtls-rprx-vision-udp443"), "vision"
    for variant in ("identity", "encryption", "post-quantum"):
        yield ("vless", "raw", "tls", None, None), variant
    for proto in ("vless", "trojan"):
        for variant in ("cert-name", "ech", "raw-header"):
            yield (proto, "raw", "tls", None, None), variant
        yield (proto, "raw", "reality", None, None), "pqv"
        for fp in ("qq", "360", "random", "randomized", "randomizednoalpn"):
            yield (proto, "raw", "tls", None, None), "fp-" + fp
        for variant in ("ws-path", "ws-fields"):
            yield (proto, "ws", "tls", None, None), variant
        for mode in ("gun", "multi"):
            yield (proto, "grpc", "tls", mode, None), "grpc-method"
        yield (proto, "xhttp", "tls", "packet-up", None), "split"
        for security in ("none", "tls", "reality"):
            for mode in ("auto", "packet-up", "stream-up", "stream-one"):
                yield (proto, "xhttp", security, mode, None), "extra"
        yield (proto, "raw", "tls", None, None), "sudoku"
        for variant in ("salamander", "mkcp-legacy", "sudoku"):
            yield (proto, "kcp", "none", None, None), variant


class Origin(http.server.BaseHTTPRequestHandler):
    lock = threading.Lock()
    receipts: ClassVar[set[str]] = set()

    def do_GET(self):
        with self.lock:
            self.receipts.add(self.path.strip("/"))
        # A complete response must not depend on propagation of a KCP close.
        body = b"moth-peer"
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    assert subprocess.check_output(["xray", "version"]).split()[:2] == [b"Xray", b"26.11.9"]
    with (
        tempfile.TemporaryDirectory() as directory,
        http.server.ThreadingHTTPServer(("127.0.0.1", 0), Origin) as origin,
    ):
        threading.Thread(target=origin.serve_forever, daemon=True).start()
        root = Path(directory)
        key, cert = certificate(root)
        try:
            matrix = [(case, None) for case in cases()] + list(option_cases())

            def check(item):
                index, (case, variant) = item
                name = "/".join(part for part in (*case, variant) if part)
                case_root = root / str(index)
                case_root.mkdir()
                try:
                    roundtrip(*case, case_root, origin.server_port, key, cert, variant)
                except Exception as error:
                    raise RuntimeError(f"{name}: fixture failed") from error
                print(
                    f"{name}: Xray 26.11.9 validated, SOCKS ready, forwarded HTTP, listeners released",
                    flush=True,
                )

            if sys.argv[2:]:
                matrix = [
                    (c, v)
                    for c, v in matrix
                    if any(pattern in "/".join(filter(None, (*c, v))) for pattern in sys.argv[2:])
                ]
                assert matrix, "no matching matrix cases"
            with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
                list(pool.map(check, enumerate(matrix)))
        finally:
            origin.shutdown()
