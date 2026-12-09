"""Seamless frontier fauna audio: planned creature cues and the far-biome ambient voices."""

import unittest

import numpy as np

from factory import catalog
from factory.paths import ASSETS, RATE
from game_bank import ambient_fauna, catalogue, cue_plan, portal_bank as bank, rendering
from procedural import quality
from processing import dsp

FRONTIER = ("protoceratops", "oviraptor", "woolly-mammoth", "woolly-mammoth-alpha", "woolly-rhino",
            "dire-wolf", "megalania")
# Species whose content defines a charge announce it with a windup; the others have none.
CHARGERS = {"woolly-mammoth-alpha", "woolly-rhino", "dire-wolf", "megalania"}
AMBIENT = {"ambient-gobekko": {"chirp", "scurry", "rustle"},
           "ambient-dicrostonyx": {"squeak", "scurry", "rustle"},
           "ambient-argentavis": {"call", "alarm", "takeoff", "flap"}}


def _row(entity, event, number, cls="creature", seconds=0.5):
    stem = f"{entity.replace('-', '_')}_{event}_{number:02d}"
    return {"id": f"sfx_{stem}", "path": f"sfx/creatures/{stem}.ogg", "category": "sfx", "class": cls,
            "entity_key": entity, "event": event, "duration_s": seconds, "lufs_m": -16.0,
            "sha256": "x", "priority": 75}


class CuePlanTest(unittest.TestCase):
    def setUp(self):
        self.rows = [_row("toxodon", "call", 1, seconds=0.8), _row("toxodon", "windup", 1),
                     _row("toxodon", "step", 1, "footstep", 0.4), {"id": "amb", "path": "ambient/a.ogg",
                                                                  "entity_key": "", "event": ""}]

    def test_a_template_copies_routing_drops_omitted_events_and_stretches_voices_only(self):
        registry = {row["id"]: {} for row in self.rows}
        spec = {"template": "toxodon", "omit": ["windup"], "stretch": {"*": 1.5}}
        added = cue_plan.extend(self.rows, registry, {"woolly-rhino": {"cues": spec}})
        self.assertEqual(added, 2)
        planned = {row["id"]: row for row in self.rows if row["entity_key"] == "woolly-rhino"}
        self.assertEqual(set(planned), {"sfx_woolly_rhino_call_01", "sfx_woolly_rhino_step_01"})
        call, step = planned["sfx_woolly_rhino_call_01"], planned["sfx_woolly_rhino_step_01"]
        self.assertEqual((call["path"], call["priority"], call["sha256"]),
                         ("sfx/creatures/woolly_rhino_call_01.ogg", 75, ""))
        self.assertAlmostEqual(call["duration_s"], 1.2)
        self.assertAlmostEqual(step["duration_s"], 0.4)
        self.assertEqual(self.rows[-1]["id"], "amb", "planned rows join the creature block")
        self.assertIn("game_input", registry["sfx_woolly_rhino_call_01"])

    def test_a_species_with_rows_of_its_own_is_left_alone(self):
        registry = {row["id"]: {} for row in self.rows}
        self.assertEqual(cue_plan.extend(self.rows, registry, {"toxodon": {"cues": {"template": "toxodon"}}}), 0)
        with self.assertRaisesRegex(ValueError, "lacks"):
            cue_plan.extend(self.rows, registry, {"x": {"cues": {"template": "toxodon", "omit": ["roar"]}}})

    def test_frontier_species_have_profiles_and_windups_only_when_they_charge(self):
        manifest, _, inputs = catalogue.game_inputs()
        events = {}
        for row in inputs:
            events.setdefault(row["entity_key"], set()).add(row["event"])
        for key in FRONTIER:
            with self.subTest(species=key):
                self.assertIn(key, catalogue.profiles())
                self.assertTrue({"call", "attack", "hit", "death", "step", "run_step"} <= events[key])
                self.assertEqual("windup" in events[key], key in CHARGERS)
        self.assertEqual(len({row["id"] for row in manifest["assets"]}), len(manifest["assets"]))


class AmbientFaunaTest(unittest.TestCase):
    def test_every_ambient_species_has_its_event_set(self):
        found = {}
        for _, entity, event, *_ in ambient_fauna.CUES:
            found.setdefault(entity, set()).add(event)
        self.assertEqual(found, AMBIENT)

    def test_synths_are_deterministic_and_pass_the_master_gate(self):
        for cue in bank.cues(bank.FAUNA):
            with self.subTest(cue=cue.row["id"]):
                self.assertTrue(cue.row["path"].startswith("sfx/fauna/ambient_"))
                time = np.arange(round(cue.row["duration_s"] * RATE)) / RATE
                first = cue.synth(time, RATE, np.random.default_rng(3))
                self.assertTrue(np.array_equal(first, cue.synth(time, RATE, np.random.default_rng(3))))
                mastered = quality.master(first, 1, "weather", False)
                mastered = dsp.gain(mastered, cue.target - dsp.loudness(mastered))
                if dsp.db(quality.true_peak(mastered)) < quality.PEAK_LIMIT:
                    quality.enforce(quality.metrics(mastered, False), cue.row["id"], False)

    def test_installed_rows_and_receipts_cover_every_cue(self):
        manifest, registry = catalog.load_manifest(), catalog.load_registry()
        rows = {row["id"]: row for row in manifest["assets"]}
        for cue in bank.cues(bank.FAUNA):
            identifier = cue.row["id"]
            with self.subTest(cue=identifier):
                row, receipt = rows[identifier], registry[identifier]
                for field in ("path", "entity_key", "event", "class", "max_distance_m", "priority"):
                    self.assertEqual(row[field], cue.row[field], field)
                self.assertEqual(rendering.digest(ASSETS / row["path"]), row["sha256"])
                self.assertEqual((receipt["generator"], receipt["sha256"], receipt["sources"]),
                                 ("ambient-fauna", row["sha256"], []))


if __name__ == "__main__":
    unittest.main()
