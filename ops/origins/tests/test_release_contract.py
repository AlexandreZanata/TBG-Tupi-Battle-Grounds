"""Contract selection must not route existing peers to an incompatible release."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "release_contract.py"
SPEC = importlib.util.spec_from_file_location("release_contract", SCRIPT)
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)


class ContractTest(unittest.TestCase):
    def setUp(self):
        self.base = dict(format=1, catalog="a"*64, schema="b"*64, authority="c"*64,
                         edge="d"*64, checkpoint="TBGWH001", runtime="TBGHOT01",
                         wire="1.10", edge_abi=1)

    def test_gameplay_updates_keep_only_compatible_seats(self):
        self.assertEqual(release.plan(self.base, self.base), "client-only")
        self.assertEqual(release.plan(self.base, {**self.base, "authority": "e"*64}), "live-handoff")
        for field in release.CONTRACT:
            with self.subTest(field=field):
                self.assertEqual(release.plan(self.base, {**self.base, field: "changed"}), "incompatible")

    def test_incomplete_or_future_descriptors_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "release-contract.json"
            for content in ["{}", '{"format":2}', "x"*4097]:
                path.write_text(content)
                with self.assertRaises(ValueError):
                    release.read(path)


if __name__ == "__main__":
    unittest.main()
