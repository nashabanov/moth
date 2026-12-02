import struct
import unittest

from ci_single_route import is_baseline_receipt


class BaselineReceiptTest(unittest.TestCase):
    def test_only_the_response_to_this_question_counts(self):
        question = b"\x03abc\x07invalid\0\0\x01\0\x01"
        header = struct.pack("!6H", 7, 0x8183, 1, 0, 0, 0)
        self.assertTrue(is_baseline_receipt(header + question, 7, question))
        for packet in (
            header[:5],
            header + question[:-1],
            header + question.replace(b"abc", b"xyz"),
            struct.pack("!6H", 8, 0x8183, 1, 0, 0, 0) + question,
            struct.pack("!6H", 7, 0x0100, 1, 0, 0, 0) + question,
        ):
            self.assertFalse(is_baseline_receipt(packet, 7, question))
