"""AF03 exported family invariants under approved recipe variations."""

import unittest

from factory import build, recipes
from factory.paths import ASSETS
from validators.topology import _contains_overlap


class TheropodExports(unittest.TestCase):
    def test_art002_i03_art003_i07_presets_share_a_grounded_atlas_and_topology(self):
        signatures = set()
        for asset_id in ("raptor_forest", "raptor_agile", "raptor_robust"):
            with self.subTest(asset=asset_id):
                recipe = recipes.load(asset_id)
                data = (ASSETS / "creatures" / asset_id / "lod0.glb").read_bytes()
                metrics, findings, _ = build.inspect_lod(recipe, data)
                self.assertEqual(findings, [])
                self.assertEqual(metrics["primitives"], 1)
                self.assertEqual(metrics["materials"], 1)
                self.assertEqual(metrics["textures"], 1)
                self.assertEqual(metrics["aabb"]["min"][1], 0)
                self.assertAlmostEqual(metrics["aabb"]["max"][1],
                                       recipe["sections"]["anatomy"]["height_m"], places=3)
                signatures.add(metrics["topology_sha256"])
        self.assertEqual(len(signatures), 1)

    def test_art003_i05_uv_overlap_rejects_shared_interior_and_accepts_a_diagonal_seam(self):
        def triangle(*corners):
            return [(corner, index) for index, corner in enumerate(corners)]

        first = triangle((0, 0), (16, 0), (16, 16))
        second = triangle((0, 0), (16, 16), (0, 16))
        overlapping = triangle((8, 4), (20, 6), (12, 15))
        self.assertFalse(_contains_overlap([first, second]))
        self.assertTrue(_contains_overlap([first, overlapping]))
