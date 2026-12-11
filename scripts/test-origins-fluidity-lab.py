"""Exercise the profile window used by native fluidity reports (C026-I04)."""

import csv
import importlib.util
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest


spec = importlib.util.spec_from_file_location("fluidity_lab", Path(__file__).with_name("origins-fluidity-lab.py"))
lab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lab)


class ProfileWindowTests(unittest.TestCase):
    def test_summary_excludes_telemetry_after_the_profile_finishes(self):
        with TemporaryDirectory() as directory:
            fixture = Path(directory)
            (fixture / "plan.json").write_text(json.dumps({"seconds": 0.032}))
            (fixture / "profile.json").write_text(json.dumps({
                "frames": {"frames": 3},
                "ready_after_seconds": 2.0,
                "frame_ms_samples": [8.0, 12.0, 20.0],
            }))
            with (fixture / "timeline.csv").open("w", newline="") as output:
                rows = csv.writer(output)
                rows.writerow(("t", "dt_ms", "snaps"))
                rows.writerows(((6.992, 12, 1024), (7.0, 8, 2), (7.012, 12, 1),
                                (7.032, 20, 1), (7.132, 100, 1024)))
            summary = lab.summarize(fixture)

        self.assertEqual(summary["frame_source"], "profile_aligned_timeline")
        self.assertEqual(summary["frames"], 3)
        self.assertEqual(summary["ft_max"], 20.0)
        self.assertEqual(summary["low_01pct_fps"], 50.0)
        self.assertEqual(summary["net"]["snap_per_s"], 100.0)

    def test_an_ambiguous_match_does_not_invent_telemetry(self):
        rows = [{"t": 4.992 + 0.004 * n, "dt_ms": 4.0} for n in range(9)]

        match, status = lab.align_profile_frames(rows, [4.0] * 3, 0.0, 0.008)

        self.assertEqual(match, [])
        self.assertEqual(status, "ambiguous_profile_match")


if __name__ == "__main__":
    unittest.main()
