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

PROFILE_ROWS = ((6.992, 12, 1024, 1), (7.0, 8, 2, 1), (7.012, 12, 1, 1), (7.032, 20, 1, 2))
TRAILER = (7.132, 100, 1024, 2)


class ProfileWindowTests(unittest.TestCase):
    def fixture(self, rows, *, recorded=True):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        fixture = Path(directory.name)
        (fixture / "plan.json").write_text(json.dumps({"seconds": 0.032}))
        profile = {"frames": {"frames": 3}, "ready_after_seconds": 2.0}
        if recorded:
            profile["frame_ms_samples"] = [8.0, 12.0, 20.0]
        (fixture / "profile.json").write_text(json.dumps(profile))
        if rows is not None:
            with (fixture / "timeline.csv").open("w", newline="") as output:
                writer = csv.writer(output)
                writer.writerow(("t", "dt_ms", "snaps", "p_epoch"))
                writer.writerows(rows)
        return fixture

    def test_summary_excludes_telemetry_after_the_profile_finishes(self):
        summary = lab.summarize(self.fixture((*PROFILE_ROWS, TRAILER)))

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

    def test_bad_telemetry_outside_window_keeps_the_match(self):
        rows = (("truncated", 12, 0, 0), *PROFILE_ROWS, (7.020, 100, 1024, 2))
        summary = lab.summarize(self.fixture(rows), region_epochs=True)

        self.assertEqual(summary["frame_alignment"], "matched")
        self.assertEqual(summary["net"]["snap_per_s"], 100.0)
        self.assertIsNone(summary["region_epoch_changes"])
        self.assertEqual(summary["region_epoch_error"], "invalid_timeline_clock")

    def test_bad_clock_at_window_or_predecessor_uses_the_profile(self):
        for index in (0, 2):
            with self.subTest(index=index):
                rows = list(PROFILE_ROWS)
                rows[index] = ("truncated", *rows[index][1:])
                summary = lab.summarize(self.fixture(rows))

                self.assertEqual(summary["frame_source"], "profile_samples")
                self.assertEqual(summary["frame_alignment"], "invalid_timeline_clock")
                self.assertEqual(summary["frames"], 3)
                self.assertIsNone(summary["net"]["snap_per_s"])

    def test_unreadable_timeline_keeps_usable_profile_samples(self):
        fixture = self.fixture(PROFILE_ROWS)
        with (fixture / "timeline.csv").open("ab") as output:
            output.write(b"\xff\n")
        summary = lab.summarize(fixture, region_epochs=True)

        self.assertEqual(summary["frame_source"], "profile_samples")
        self.assertEqual(summary["frame_alignment"], "unreadable_timeline")
        self.assertEqual(summary["ft_max"], 20.0)
        self.assertIsNone(summary["region_epoch_changes"])
        self.assertEqual(summary["region_epoch_error"], "unreadable_timeline")

    def test_missing_timeline_keeps_usable_profile_samples(self):
        summary = lab.summarize(self.fixture(None))

        self.assertEqual(summary["frame_source"], "profile_samples")
        self.assertEqual(summary["frame_alignment"], "no_timeline")
        self.assertEqual(summary["frames"], 3)

    def test_historical_estimate_requires_an_ordered_usable_window(self):
        ordered = lab.summarize(self.fixture((*PROFILE_ROWS, TRAILER), recorded=False))
        self.assertEqual(ordered["frame_source"], "timeline_estimate")
        self.assertEqual(ordered["frames"], 1)
        self.assertEqual(ordered["ft_max"], 100.0)

        reversed_clock = (*PROFILE_ROWS, (7.020, 100, 1024, 2))
        invalid = lab.summarize(self.fixture(reversed_clock, recorded=False))
        self.assertEqual(invalid["status"], "no_frame_samples")
        self.assertEqual(invalid["frame_alignment"], "invalid_timeline_clock")


if __name__ == "__main__":
    unittest.main()
