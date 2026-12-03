"""Finishing a wire rotation must reopen admissions for the slot the gateway selected."""

import pathlib
import subprocess
import tempfile
import unittest

OPS = pathlib.Path(__file__).resolve().parents[1]
DRIVER = r"""
set -Eeuo pipefail
state=$1
operation=$2
source "$3/new-edge-wire.sh"
edge_running_release() { echo "edge $1"; }
ctl() { echo "OK serving b peers=0 frozen=0 attached=0"; }
gate_open() { echo opened; }
edge_complete
"""


class EdgeComplete(unittest.TestCase):
    def run_complete(self, active):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            state, operation = root / "state", root / "operation"
            state.mkdir()
            operation.mkdir()
            (state / "active").write_text(active)
            (operation / "original-edge").write_text("/opt/tbg-origins/releases/old\n")
            (operation / "old").write_text("a\n")
            (operation / "new").write_text("b\n")
            (operation / "release").write_text("/opt/tbg-origins/releases/new\n")
            return subprocess.run(
                ["bash", "-c", DRIVER, "edge-complete", str(state), str(operation), str(OPS)],
                capture_output=True,
                text=True,
                check=False,
            )

    def test_gateway_state_without_newline_reopens_admissions(self):
        # The live gateway stores exactly "b" (0.7.0 rollout, 2026-12-03).
        result = self.run_complete("b")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("edge /opt/tbg-origins/releases/new", result.stdout)
        self.assertIn("opened", result.stdout)

    def test_unknown_slot_keeps_admissions_closed(self):
        result = self.run_complete("c")
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("opened", result.stdout)


if __name__ == "__main__":
    unittest.main()
