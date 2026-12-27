"""Portable checks for the local Xray matrix origin."""
import http.client
import http.server
import threading
import unittest

from profile_peer import Origin


class OriginTest(unittest.TestCase):
    def test_response_is_complete_without_a_transport_eof(self):
        with http.server.HTTPServer(("127.0.0.1", 0), Origin) as server:
            server.timeout = 3
            thread = threading.Thread(target=server.handle_request)
            thread.start()
            client = http.client.HTTPConnection(*server.server_address, timeout=3)
            try:
                client.request("GET", "/framing")
                response = client.getresponse()
                self.assertEqual(response.length, len(b"moth-peer"))
                self.assertEqual(response.read(), b"moth-peer")
                self.assertIn("framing", Origin.receipts)
            finally:
                client.close()
                thread.join(4)
                Origin.receipts.discard("framing")
