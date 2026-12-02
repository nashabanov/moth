import socket
import unittest

from rig import receipt, verify_delivery


class DeliveryTest(unittest.TestCase):
    def test_receipt_requires_same_family_and_fresh_challenge(self):
        nonce = bytes(range(16))
        reply = receipt(socket.AF_INET, nonce)
        self.assertTrue(verify_delivery(socket.AF_INET, nonce, reply))
        self.assertFalse(verify_delivery(socket.AF_INET6, nonce, reply))
        self.assertFalse(verify_delivery(socket.AF_INET, nonce[::-1], reply))
        self.assertFalse(verify_delivery(socket.AF_INET, nonce, nonce))
