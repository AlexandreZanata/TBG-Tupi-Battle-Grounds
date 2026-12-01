"""SR13 farm creatures: the toxodon, its ancestral mini-boss and the capybara elder."""

import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS

TOXODON_CLIPS = {"Idle", "Graze", "Walk", "Run", "Attack", "Windup", "Charge", "Hit", "Death"}
CAPYBARA_CLIPS = {"Idle", "Graze", "Walk", "Run", "Attack", "Hit", "Death"}


def _inspect(asset_id):
    recipe = recipes.load(asset_id)
    data = (ASSETS / "creatures" / asset_id / "lod0.glb").read_bytes()
    metrics, findings, _ = build.inspect_lod(recipe, data)
    return recipe, data, metrics, findings


class FarmCreatureExports(unittest.TestCase):
    def test_sr13_toxodon_and_ancestral_share_rig_triangles_and_clips(self):
        """The mini-boss is a recipe variant: same rig, triangle budget and clips, larger.

        UV seam splits (and so the exported vertex count) may differ slightly,
        because the mesh is unwrapped after scaling to the recipe length.
        """
        shared, lengths = set(), {}
        for asset_id in ("toxodon", "toxodon_ancestral"):
            with self.subTest(asset=asset_id):
                recipe, data, metrics, findings = _inspect(asset_id)
                self.assertEqual(findings, [])
                self.assertEqual((metrics["primitives"], metrics["materials"], metrics["textures"]), (1, 1, 3))
                self.assertEqual(metrics["aabb"]["min"][1], 0)
                length = metrics["aabb"]["max"][2] - metrics["aabb"]["min"][2]
                self.assertAlmostEqual(length, recipe["sections"]["anatomy"]["length_m"], places=2)
                self.assertTrue(4000 <= metrics["triangles"] <= 6000, metrics["triangles"])
                self.assertEqual(set(metrics["animations"]), TOXODON_CLIPS)
                shared.add((metrics["triangles"], metrics["bones"],
                            tuple(sorted(metrics["animations"]))))
                lengths[asset_id] = length
        self.assertEqual(len(shared), 1)
        self.assertGreater(lengths["toxodon_ancestral"], lengths["toxodon"] * 1.25)

    def test_sr13_toxodon_stands_about_one_and_a_half_meters(self):
        _, _, metrics, _ = _inspect("toxodon")
        self.assertTrue(1.3 <= metrics["aabb"]["max"][1] <= 1.75, metrics["aabb"])

    def test_sr13_capybara_elder_is_a_larger_capybara(self):
        recipe, _, metrics, findings = _inspect("capybara_elder")
        self.assertEqual(findings, [])
        length = metrics["aabb"]["max"][2] - metrics["aabb"]["min"][2]
        self.assertAlmostEqual(length, recipe["sections"]["anatomy"]["length_m"], places=2)
        self.assertEqual(set(metrics["animations"]), CAPYBARA_CLIPS)
        self.assertLessEqual(metrics["triangles"], 8000)

    def test_sr13_registry_binds_states_speeds_and_creatures(self):
        assets = registry.load()["assets"]
        expected = {"toxodon": "toxodon", "toxodon_ancestral": "toxodon-ancestral", "capybara_elder": "capybara-elder"}
        for asset_id, creature in expected.items():
            with self.subTest(asset=asset_id):
                entry = assets[asset_id]
                self.assertIn({"kind": "creature", "id": creature}, entry["definitions"])
        for asset_id in ("toxodon", "toxodon_ancestral"):
            entry = assets[asset_id]
            self.assertEqual(entry["rig"], "ungulate_quadruped_v1")
            self.assertEqual(set(entry["animations"]),
                             {"idle", "graze", "walk", "run", "attack", "windup", "charge", "hit", "death"})
            self.assertEqual(entry["locomotion_mm_per_s"], {"walk": 900, "run": 2600, "charge": 4200})
        self.assertEqual(assets["capybara_elder"]["rig"], "rodent_quadruped_v1")
        self.assertEqual(assets["capybara_elder"]["locomotion_mm_per_s"], {"walk": 1200, "run": 2800})


if __name__ == "__main__":
    unittest.main()
