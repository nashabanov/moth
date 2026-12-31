import os
import socket
import unittest
from contextlib import redirect_stdout
from io import StringIO
from itertools import count
from unittest.mock import MagicMock, patch

import rig

with patch.dict(os.environ, GITHUB_WORKSPACE="."):
    import ci_full_tunnel as tunnel


class ExchangeTest(unittest.TestCase):
    def setUp(self):
        self.log = StringIO()
        self.enterContext(redirect_stdout(self.log))
        self.enterContext(patch.dict(os.environ, MOTH_RIG_CHANNEL="cargo", MOTH_RIG_INSTALL="reinstall"))
        self.clients = []
        self.nonces = []
        self.lines = []
        for address in (tunnel.PEER, tunnel.DNS, tunnel.V4, tunnel.V6):
            family = socket.AF_INET6 if ":" in address else socket.AF_INET
            for proto in ("TCP", "UDP"):
                nonce = bytes([len(self.clients) + 1]) * 16
                self.nonces.append(nonce)
                self.lines.append(f"received {proto} {family.name} {nonce.hex()} {address}")
                client = MagicMock()
                client.__enter__.return_value = client
                local = "fd00::1" if family == socket.AF_INET6 else "192.0.2.1"
                client.getsockname.return_value = (local, 51000)
                reply = rig.receipt(family, nonce)
                client.makefile.return_value.__enter__.return_value.read.return_value = reply
                client.recv.return_value = reply
                self.clients.append(client)

        self.sockets = self.enterContext(patch("rig.socket.socket", side_effect=self.clients))
        self.enterContext(patch("rig.secrets.token_bytes", side_effect=self.nonces))
        self.peer = self.enterContext(patch.object(tunnel.Path, "read_text", return_value="\n".join(self.lines)))
        self.route = self.enterContext(patch.object(tunnel, "route", return_value={"interface": "utun4"}))
        self.status = MagicMock(return_value={"phase": "connected", "generation": 42, "config": "private"})
        self.enterContext(patch.object(tunnel, "time")).monotonic.side_effect = count()
        self.enterContext(patch.object(rig, "time")).monotonic.side_effect = count(step=2)

    def test_last_ipv6_timeout_can_be_correlated_before_send(self):
        client = self.clients[-1]
        before_send = []
        client.sendall.side_effect = lambda _: before_send.append(self.log.getvalue().splitlines()[-1])
        error = TimeoutError()
        client.recv.side_effect = error
        near_match = self.lines[-1].replace(self.nonces[-1].hex(), self.nonces[-1].hex() + "0")
        self.peer.return_value = "\n".join(self.lines[:-1] + [near_match])
        with self.assertRaises(TimeoutError) as caught:
            tunnel.exchanges(True, "down", self.status)
        self.assertIs(caught.exception, error)
        self.assertEqual(self.sockets.call_count, 8)
        client.sendall.assert_called_once_with(self.nonces[-1])
        client.recv.assert_called_once_with(1024)
        for field in ("attempt=8", f"nonce={self.nonces[-1].hex()}", "family=AF_INET6", "kind=SOCK_DGRAM",
                      "destination=[2001:db8:4078::45]:40771", "local=[fd00::1]:51000"):
            self.assertIn(field, before_send[0])
        log = self.log.getvalue()
        self.assertIn("scenario=down channel=cargo install=reinstall path=tunnel", log)
        self.assertIn("stage=recv elapsed=2.000s", log)
        self.assertIn("peer=missing phase=connected generation=42 interface=utun4", log)
        self.assertNotIn("private", log)
        self.route.assert_called_once_with(tunnel.V6, "-inet6", missing_ok=True)

    def test_first_receipts_need_one_send_and_exact_transcripts(self):
        tunnel.exchanges(True, "down", self.status)
        self.assertEqual(self.sockets.call_count, 8)
        for client, nonce in zip(self.clients, self.nonces):
            client.settimeout.assert_called_once_with(2)
            client.sendall.assert_called_once_with(nonce)
        self.assertIn(f"verified AF_INET6 SOCK_DGRAM {self.nonces[-1].hex()}\n", self.log.getvalue())
        self.status.assert_not_called()
        self.route.assert_not_called()

    def test_late_reply_cannot_rescue_the_first_timeout(self):
        client = self.clients[-1]
        client.recv.side_effect = [TimeoutError(), client.recv.return_value]
        with self.assertRaises(TimeoutError):
            tunnel.exchanges(True, "down", self.status)
        self.assertIn("peer=matched", self.log.getvalue())
        client.recv.assert_called_once_with(1024)
        client.sendall.assert_called_once_with(self.nonces[-1])

    def test_persistent_loss_with_wrong_guest_source(self):
        self.clients[1].recv.side_effect = TimeoutError()
        self.peer.return_value = self.lines[0] + "\n" + self.lines[1].replace(tunnel.PEER, "192.0.2.1")
        with self.assertRaises(TimeoutError):
            tunnel.exchanges(True, "down", self.status)
        self.assertIn("peer=unexpected-source", self.log.getvalue())
        self.clients[1].sendall.assert_called_once_with(self.nonces[1])
        self.assertEqual(self.sockets.call_count, 2)

    def test_connect_failure_stops_before_send(self):
        self.clients[0].connect.side_effect = ConnectionRefusedError()
        with self.assertRaises(ConnectionRefusedError):
            tunnel.exchanges(False, "down")
        self.assertIn("stage=connect", self.log.getvalue())
        self.clients[0].sendall.assert_not_called()
        self.assertEqual(self.sockets.call_count, 1)

    def test_send_failure_stops_before_recv(self):
        self.clients[1].sendall.side_effect = OSError()
        with self.assertRaises(OSError):
            tunnel.exchanges(True, "down", self.status)
        self.assertIn("stage=send", self.log.getvalue())
        self.clients[1].sendall.assert_called_once_with(self.nonces[1])
        self.clients[1].recv.assert_not_called()
        self.assertEqual(self.sockets.call_count, 2)

    def test_failed_observers_preserve_tcp_timeout(self):
        error = TimeoutError()
        client = self.clients[0]
        client.makefile.return_value.__enter__.return_value.read.side_effect = error
        self.peer.side_effect = OSError("private")
        self.status.side_effect = ValueError("private")
        self.route.side_effect = RuntimeError("private")
        with self.assertRaises(TimeoutError) as caught:
            tunnel.exchanges(True, "down", self.status)
        self.assertIs(caught.exception, error)
        self.assertIn("peer=unavailable daemon=unavailable interface=unavailable", self.log.getvalue())
        self.assertNotIn("private", self.log.getvalue())
        client.sendall.assert_called_once_with(self.nonces[0])
        self.assertEqual(self.sockets.call_count, 1)

    def test_wrong_receipt_is_terminal(self):
        self.clients[1].recv.return_value = b"private"
        with self.assertRaisesRegex(ValueError, "unexpected peer receipt"):
            tunnel.exchanges(True, "down", self.status)
        self.clients[1].sendall.assert_called_once_with(self.nonces[1])
        self.assertNotIn("private", self.log.getvalue())
        self.status.assert_not_called()

    def test_wrong_source_fails_after_valid_receipt(self):
        self.peer.return_value = self.lines[0] + "\n" + self.lines[1].replace(tunnel.PEER, "192.0.2.1")
        with self.assertRaisesRegex(RuntimeError, "deadline exceeded"):
            tunnel.exchanges(True, "down", self.status)
        self.clients[1].sendall.assert_called_once_with(self.nonces[1])
        self.assertEqual(self.sockets.call_count, 2)

    def test_negative_probe_never_retries(self):
        self.clients[0].recv.side_effect = TimeoutError()
        self.assertTrue(rig.unreachable(socket.AF_INET6, tunnel.V6))
        self.clients[0].sendall.assert_called_once_with(self.nonces[0])
        self.assertEqual(self.sockets.call_count, 1)
        self.assertNotIn("nonce=", self.log.getvalue())
