import subprocess
import unittest
from unittest.mock import patch

from ci_single_route import route

from ci_link import check_command


class CommandTest(unittest.TestCase):
    def test_only_the_expected_command_for_this_outage_is_accepted(self):
        token = "1" * 32
        check_command({"op": "inspect", "outage": token}, "inspect", token)
        for message in ({"op": "restore", "outage": token},
                        {"op": "inspect", "outage": "0" * 32}):
            with self.assertRaises(ValueError):
                check_command(message, "inspect", token)

    def test_kernel_reports_absent_route_even_when_route_exits_zero(self):
        missing = subprocess.CompletedProcess([], 0, "", "route: writing to routing socket: not in table\n")
        with patch("subprocess.run", return_value=missing):
            self.assertIsNone(route("2001:db8::1", "-inet6", missing_ok=True))
