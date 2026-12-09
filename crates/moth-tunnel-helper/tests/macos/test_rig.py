import socket
import unittest
from contextlib import redirect_stdout
from io import StringIO
from threading import Thread

import rig
from rig import receipt, verify_delivery


class DeliveryTest(unittest.TestCase):
    def test_receipt_requires_same_family_and_fresh_challenge(self):
        nonce = bytes(range(16))
        reply = receipt(socket.AF_INET, nonce)
        self.assertTrue(verify_delivery(socket.AF_INET, nonce, reply))
        self.assertFalse(verify_delivery(socket.AF_INET6, nonce, reply))
        self.assertFalse(verify_delivery(socket.AF_INET, nonce[::-1], reply))
        self.assertFalse(verify_delivery(socket.AF_INET, nonce, nonce))

    def test_tcp_peer_records_ipv6_source_and_returns_complete_receipt(self):
        nonce = bytes(range(16))
        transcript = StringIO()
        with socket.socket(socket.AF_INET6, socket.SOCK_STREAM) as listener:
            listener.bind(("::1", 0))
            listener.listen()
            with socket.create_connection(listener.getsockname()[:2], timeout=2) as client:
                worker = Thread(target=rig.answer_tcp, args=(listener,))
                with redirect_stdout(transcript):
                    worker.start()
                    client.sendall(nonce[:5])
                    client.sendall(nonce[5:])
                    with client.makefile("rb") as stream:
                        self.assertEqual(stream.read(16), receipt(socket.AF_INET6, nonce))
                    worker.join(2)
        self.assertIn(f"received TCP AF_INET6 {nonce.hex()} ::1", transcript.getvalue())

    def test_guest_answers_precommit_root_ns_and_logs_its_receipt(self):
        import struct
        from unittest.mock import patch
        import full_peer
        query = struct.pack("!6H", 123, 0x0100, 1, 0, 0, 0) + b"\0" + struct.pack("!HH", 2, 1)
        with patch.object(full_peer, "record") as log:
            response = full_peer.answer(query, "::1")
        self.assertEqual(struct.unpack_from("!6H", response)[:4], (123, 0x8500, 1, 1))
        log.assert_called_once_with("received DNS verification type=2 ::1")

    def test_controlled_dns_answers_only_fresh_label_in_fixture_zone(self):
        import struct
        name = bytes(range(16)).hex().encode()
        query = (struct.pack("!6H", 42, 0x0100, 1, 0, 0, 0)
                 + bytes([len(name)]) + name + b"\x04moth\x04test\x00"
                 + struct.pack("!HH", 28, 1))
        label, qtype, reply = rig.dns_answer(query, "198.51.100.45", "2001:db8:4077::45")
        self.assertEqual(qtype, 28)
        self.assertEqual(label, name.decode())
        self.assertEqual(struct.unpack("!6H", reply[:12]), (42, 0x8500, 1, 1, 0, 0))
        self.assertTrue(reply.endswith(socket.inet_pton(socket.AF_INET6, "2001:db8:4077::45")))
        self.assertIsNone(rig.dns_answer(query.replace(b"moth", b"else"), "127.0.0.1", "::1"))
