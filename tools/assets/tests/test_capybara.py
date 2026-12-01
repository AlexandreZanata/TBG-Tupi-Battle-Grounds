"""SR12 capybara export: validated, grounded, the declared clip set, locomotion and binding."""

import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS

CLIPS = {"Idle", "Graze", "Walk", "Run", "Attack", "Hit", "Death"}


class CapybaraExport(unittest.TestCase):
    def test_sr12_capybara_passes_validation_grounded_at_recipe_length(self):
        recipe = recipes.load("capybara")
        data = (ASSETS / "creatures" / "capybara" / "lod0.glb").read_bytes()
        metrics, findings, _ = build.inspect_lod(recipe, data)
        self.assertEqual(findings, [])
        self.assertEqual((metrics["primitives"], metrics["materials"], metrics["textures"]), (1, 1, 3))
        self.assertEqual(metrics["aabb"]["min"][1], 0)
        length = metrics["aabb"]["max"][2] - metrics["aabb"]["min"][2]
        self.assertAlmostEqual(length, recipe["sections"]["anatomy"]["length_m"], places=2)
        # A barrel-bodied rodent: shoulder and ears well under its length.
        self.assertLess(metrics["aabb"]["max"][1], 0.7)
        self.assertEqual(set(metrics["animations"]), CLIPS)
        self.assertLessEqual(metrics["triangles"], 8000)

    def test_sr12_registry_entry_declares_states_speeds_and_the_creature_binding(self):
        entry = registry.load()["assets"]["capybara"]
        self.assertEqual(set(entry["animations"]), {"idle", "graze", "walk", "run", "attack", "hit", "death"})
        self.assertEqual(entry["locomotion_mm_per_s"], {"walk": 1200, "run": 2800})
        self.assertEqual(entry["rig"], "rodent_quadruped_v1")
        self.assertIn({"kind": "creature", "id": "capybara"}, entry["definitions"])
