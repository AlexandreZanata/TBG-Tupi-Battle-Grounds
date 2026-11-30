"""End-to-end factory run; skipped with a stated reason when Blender is unavailable (AF02)."""

import subprocess
import sys
import unittest

from factory import blender, registry
from factory.log import FactoryError
from factory.paths import TOOLS_ROOT


def blender_problem():
    try:
        blender.version(blender.locate())
    except FactoryError as error:
        return f"deferred: {error.message}; {error.hint}"
    return None


@unittest.skipIf(blender_problem(), blender_problem())
class FixtureBuild(unittest.TestCase):
    def test_art013_i05_a_forced_rebuild_reproduces_the_published_bytes_on_this_host(self):
        before = registry.REGISTRY.read_bytes()
        completed = subprocess.run([sys.executable, str(TOOLS_ROOT / "cli.py"), "build", "--changed", "--force"],
                                   capture_output=True, text=True, timeout=900)
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(registry.REGISTRY.read_bytes(), before)
        self.assertEqual(registry.validate_files(registry.load()), [])


if __name__ == "__main__":
    unittest.main()
