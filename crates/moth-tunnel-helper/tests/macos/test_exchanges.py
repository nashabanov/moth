import os
import socket
import unittest
from contextlib import redirect_stdout
from io import StringIO
from unittest.mock import MagicMock, patch

import rig

with patch.dict(os.environ, GITHUB_WORKSPACE="."):
    import ci_full_tunnel as tunnel


class ExchangeTest(unittest.TestCase):
    def setUp(self):
        self.log = StringIO()
        self.enterContext(redirect_stdout(self.log))
        self.clients = []
        self.enterContext(patch("rig.socket.socket", side_effect=self.client))
        self.enterContext(patch("rig.secrets.token_bytes", side_effect=[
            bytes([i]) * 16 for i in range(1, 9)
        ]))
        self.enterContext(patch.object(tunnel, "transcript"))

    def client(self, family, kind):
        client = MagicMock()
        client.__enter__.return_value = client
        self.clients.append(client)
        nonce = bytes([len(self.clients)]) * 16
        reply = rig.receipt(family, nonce)
        local = "fd00::1" if family == socket.AF_INET6 else "192.0.2.1"
        client.getsockname.return_value = (local, 51000)
        client.makefile.return_value.__enter__.return_value.read.return_value = reply
        client.recv.return_value = reply
        if len(self.clients) == 8:
            client.sendall.side_effect = lambda _: setattr(self, "before_send", self.log.getvalue())
            client.recv.side_effect = TimeoutError()
        return client

    def test_last_ipv6_timeout_can_be_correlated_before_send(self):
        with self.assertRaises(TimeoutError):
            tunnel.exchanges(True)
        nonce = bytes([8]) * 16
        self.assertEqual(len(self.clients), 8)
        self.clients[-1].sendall.assert_called_once_with(nonce)
        line = self.before_send.splitlines()[-1]
        for field in ("attempt=8", f"nonce={nonce.hex()}", "family=AF_INET6", "kind=SOCK_DGRAM",
                      "destination=[2001:db8:4078::45]:40771", "local=[fd00::1]:51000"):
            self.assertIn(field, line)
        self.assertIn("stage=recv", self.log.getvalue())
