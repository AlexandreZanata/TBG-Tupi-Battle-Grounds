"""Starter herbivore mounts: Parasaurolophus and Triceratops forms, clips, speeds, saddles and bindings."""

import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS
from generators import herbivore_mount_family as shared
from generators import parasaurolophus_family, triceratops_family

FAMILIES = {
    "parasaurolophus": (parasaurolophus_family, ("parasaurolophus", "parasaurolophus-adult", "parasaurolophus-alpha")),
    "triceratops": (triceratops_family, ("triceratops", "triceratops-adult", "triceratops-alpha")),
}
CLIPS = {"Idle", "Walk", "Run", "Attack", "AttackLow", "Hit", "Death"}
LEG_JOINTS = ("thigh", "shin", "foot", "toe", "upperarm", "forearm", "hand", "finger")
STRIKE_COOLDOWN_TICKS = 20  # contact-strike cooldown, 1.0 s at the 20 Hz authority


class FamilyTables(unittest.TestCase):
    def test_run_speed_is_the_authoritative_step_and_the_walk_a_stroll(self):
        for family, run_cm_per_tick in ((parasaurolophus_family, 14), (triceratops_family, 13)):
            speeds = family.LOCOMOTION
            self.assertEqual(speeds["run"], run_cm_per_tick * 10 * shared.TICKS_PER_SECOND)
            self.assertTrue(0.45 <= speeds["walk"] / speeds["run"] <= 0.50, family.FAMILY)

    def test_strikes_land_inside_the_clip_and_the_cooldown_and_key_no_leg(self):
        for family, _ in FAMILIES.values():
            for clip, contact in family.CONTACT.items():
                frames = shared.strike_frames(contact)
                self.assertLess(contact, frames)
                self.assertLess(frames / shared.FPS, STRIKE_COOLDOWN_TICKS / shared.TICKS_PER_SECOND, clip)
        for joint in shared.STRIKE_JOINTS:
            self.assertFalse(joint.startswith(LEG_JOINTS), joint)
        self.assertLessEqual(len(shared.PARENTS), 40)

    def test_forms_grow_and_each_saddle_fits_a_wider_back(self):
        for family, _ in FAMILIES.values():
            lengths = [length[2] for length in family.LENGTHS]
            self.assertEqual(lengths, sorted(lengths))
            widths = [fit["half_width"] for fit in family.SADDLE]
            self.assertEqual(widths, sorted(widths))
            for fit in family.SADDLE:
                # Stirrups hang outside the blanket, which clears the measured barrel by 3 cm.
                self.assertGreater(fit["stirrup_x"], fit["half_width"] + 0.030)


class Recipes(unittest.TestCase):
    def test_each_form_binds_its_world_mount_and_each_saddle_its_form(self):
        for species, (family, keys) in FAMILIES.items():
            for stage, (asset_id, key) in enumerate(zip(family.FORMS, keys)):
                recipe = recipes.load(asset_id)
                self.assertEqual(recipe["template"], family.TEMPLATE)
                self.assertEqual(recipe["sections"]["anatomy"]["stage"], stage)
                self.assertEqual(recipe["definitions"], [{"kind": "mount", "id": key}])
                saddle_id = f"{species}_saddle" if stage == 0 else f"{asset_id}_saddle"
                saddle = recipes.load(saddle_id)
                self.assertEqual(saddle["template"], family.SADDLE_TEMPLATE)
                self.assertEqual(saddle["sections"]["fit"]["stage"], stage)


class PublishedForms(unittest.TestCase):
    def test_every_form_validates_with_the_mount_clip_set_inside_the_creature_budget(self):
        for family, _ in FAMILIES.values():
            for asset_id in family.FORMS:
                path = ASSETS / "creatures" / asset_id / "lod0.glb"
                if not path.exists():
                    self.skipTest(f"{asset_id} is not published yet")
                recipe = recipes.load(asset_id)
                metrics, findings, _ = build.inspect_lod(recipe, path.read_bytes())
                self.assertEqual(findings, [], asset_id)
                self.assertEqual(set(metrics["animations"]), CLIPS)
                self.assertLessEqual(metrics["triangles"], 10000)
                self.assertAlmostEqual(metrics["aabb"]["min"][1], 0.0, delta=0.01)  # grounded
                entry = registry.load()["assets"][asset_id]
                self.assertEqual(entry["rig"], family.RIG)
                self.assertEqual(entry["locomotion_mm_per_s"], family.LOCOMOTION)


if __name__ == "__main__":
    unittest.main()
