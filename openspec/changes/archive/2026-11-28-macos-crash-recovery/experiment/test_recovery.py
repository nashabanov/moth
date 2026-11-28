"""Contracts for the research classifier."""
import unittest

from recovery import assess


class RecoveryTest(unittest.TestCase):
    def test_replaced_resource_requires_operator(self):
        self.assertEqual(assess((1, 2), (1, 3)), "identity-changed")

    def test_matching_identity_is_not_release_authority(self):
        self.assertEqual(assess((1, 2), (1, 2)), "release-unproven")

    def test_current_state_requires_predecessor_evidence(self):
        self.assertEqual(assess(None, (1, 2)), "ownership-unknown")

    def test_absent_resource_requires_no_cleanup(self):
        self.assertEqual(assess((1, 2), None), "absent")


if __name__ == "__main__":
    unittest.main()
