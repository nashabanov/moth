"""Services for the disposable Linux guest's full-tunnel qualification."""
import ipaddress
import os
import re
import queue
import signal
import subprocess
import time
import socket
import socketserver
import ssl
import struct
import sys
import pwd
import threading
from contextlib import ExitStack

from rig import dns_answer, receipt

V4 = "203.0.113.45"
V6 = "2001:db8:4078::45"


def record(line):
    # Separate threads answer A and AAAA concurrently on the serial console.
    # Emit the complete short record and its terminator in one system call.
    os.write(sys.stdout.fileno(), (line + "\n").encode("ascii"))


def answer(query, source):
    response = dns_answer(query, V4, V6)
    if response is not None:
        label, qtype, packet = response
        record(f"received DNS {label} {qtype} {source}")
        return packet
    if len(query) < 17:
        return None
    ident, flags, questions, answers, authority, _ = struct.unpack_from("!6H", query)
    if flags & 0xf800 or (questions, answers, authority) != (1, 0, 0):
        return None
    for name in [b"\x00", b"\x11connectivitycheck\x07gstatic\x03com\x00"]:
        end = 12 + len(name)
        if query[12:end].lower() != name or len(query) < end + 4:
            continue
        qtype, qclass = struct.unpack_from("!HH", query, end)
        if qclass != 1:
            return None
        if name == b"\x00" and qtype == 2:
            data = b"\x02ns\x04moth\x04test\x00"
        elif name != b"\x00" and qtype in (1, 28):
            data = ipaddress.ip_address(V4 if qtype == 1 else V6).packed
        else:
            data = None
        header = struct.pack("!6H", ident, 0x8400 | (flags & 0x0100), 1, int(data is not None), 0, 0)
        resource_record = struct.pack("!HHHIH", 0xc00c, qtype, 1, 0, len(data)) + data if data else b""
        record(f"received DNS verification type={qtype} {source}")
        return header + query[12:end + 4] + resource_record
    return None


# Only the dedicated guest owns this child. No caller supplies a PID or command.
events = queue.SimpleQueue()
peer = ("198.51.100.45", 40770)


def start_peer():
    child = subprocess.Popen(["/usr/bin/xray", "run", "-c", "/peer.json"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(100):
        assert child.poll() is None
        try:
            with socket.create_connection(peer, timeout=1):
                return child
        except ConnectionRefusedError:
            time.sleep(.05)
    raise TimeoutError("peer startup")


def supervise():
    child = start_peer()
    record("peer ready on both families")
    while True:
        packet = events.get()
        stopped = packet.startswith(b"MOTHSTOP")
        if stopped:
            child.terminate()
            child.wait(timeout=4)
            try:
                with socket.create_connection(peer, timeout=1):
                    raise AssertionError("peer still accepting")
            except ConnectionRefusedError:
                pass
        else:
            child.send_signal(signal.SIGSTOP)
            assert os.WIFSTOPPED(os.waitpid(child.pid, os.WUNTRACED)[1])
        context = ssl.create_default_context(cafile="/fixture-ca.pem")
        with socket.create_connection((V4, 443), timeout=3) as conn:
            with context.wrap_socket(conn, server_hostname=V4) as tls:
                tls.sendall(b"GET /generate_204 HTTP/1.0\r\n\r\n")
                assert tls.recv(128).startswith(b"HTTP/1.1 204 ")
        record(f"offline origin-204 {packet.hex()}")
        restore = events.get(timeout=90)
        assert restore == b"MOTHBACK" + packet[8:]
        if stopped:
            child = start_peer()
        else:
            child.send_signal(signal.SIGCONT)
        record(f"restored {restore.hex()}")


class Handler(socketserver.BaseRequestHandler):
    def handle(self):
        port = self.server.server_address[1]
        source = self.client_address[0]
        if isinstance(self.request, tuple):
            packet, listener = self.request
            if port == 53:
                result = answer(packet, source)
            elif len(packet) == 16:
                record(f"received UDP {self.server.address_family.name} {packet.hex()} {source}")
                if (source == peer[0] and packet[:8] in (b"MOTHSTOP", b"MOTHHOLD")
                        or source == "192.168.247.1" and packet.startswith(b"MOTHBACK")):
                    events.put(packet)
                result = receipt(self.server.address_family, packet)
            else:
                return
            if result is not None:
                listener.sendto(result, self.client_address)
            return
        self.request.settimeout(4)
        if port == 443:
            with self.server.tls.wrap_socket(self.request, server_side=True) as conn:
                with conn.makefile("rb") as stream:
                    request = stream.readline(2048).split()
                    if len(request) < 2 or request[0] != b"GET":
                        return
                    match = re.fullmatch(rb"/(pending|probe)/([a-f0-9]{16})", request[1])
                    if match:
                        record(f"origin {match[2].decode()} {source}")
                        if match[1] == b"pending":
                            time.sleep(1)
                    elif request[1] != b"/generate_204":
                        return
                    while stream.readline(2048) not in (b"\r\n", b""):
                        pass
                conn.sendall(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            return
        with self.request.makefile("rb") as stream:
            if port == 53:
                length = stream.read(2)
                if len(length) != 2:
                    return
                result = answer(stream.read(int.from_bytes(length, "big")), source)
                if result:
                    self.request.sendall(len(result).to_bytes(2, "big") + result)
            else:
                nonce = stream.read(16)
                if len(nonce) == 16:
                    record(f"received TCP {self.server.address_family.name} {nonce.hex()} {source}")
                    self.request.sendall(receipt(self.server.address_family, nonce))


def main():
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain("/fixture.pem", "/fixture.key")
    with ExitStack() as servers:
        for host in (V4, V6, "198.51.100.45", "2001:db8:4077::45"):
            family = socket.AF_INET6 if ":" in host else socket.AF_INET
            for port, kind in [(53, socketserver.ThreadingTCPServer), (53, socketserver.ThreadingUDPServer),
                               (40771, socketserver.ThreadingTCPServer), (40771, socketserver.ThreadingUDPServer),
                               (443, socketserver.ThreadingTCPServer)]:
                server_type = type("Listener", (kind,), {"address_family": family, "daemon_threads": True})
                listener = servers.enter_context(server_type((host, port), Handler))
                listener.tls = tls
                threading.Thread(target=listener.serve_forever, daemon=True).start()
        supervise()


def observe_experimental_ip():
    with socket.socket(socket.AF_INET, socket.SOCK_RAW, 253) as listener:
        nobody = pwd.getpwnam("nobody")
        os.setgroups([])
        os.setgid(nobody.pw_gid)
        os.setuid(nobody.pw_uid)
        while True:
            packet, source = listener.recvfrom(1024)
            offset = (packet[0] & 15) * 4
            label = packet[offset:]
            if len(label) == 32 and all(byte in b"0123456789abcdef" for byte in label):
                record(f"received IP253 {label.decode()} {source[0]}")


if __name__ == "__main__":
    if sys.argv[1:] == ["observe-ip"]:
        observe_experimental_ip()
    else:
        main()
