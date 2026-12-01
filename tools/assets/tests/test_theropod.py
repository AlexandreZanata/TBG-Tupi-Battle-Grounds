"""AF03 and SR02 exported family invariants under approved recipe variations."""

import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS
from validators import topology
from validators.glb import Glb
from validators.topology import _contains_overlap


class TheropodExports(unittest.TestCase):
    def test_art002_i03_art003_i07_presets_share_a_grounded_atlas_and_topology(self):
        signatures = set()
        for asset_id in ("raptor_agile", "raptor_robust"):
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

    def test_sr02_proposals_share_topology_rig_and_clips(self):
        """ADR-0022: A, B and C differ only in paint and sculpt detail."""
        shared = set()
        for asset_id in ("raptor_forest_a", "raptor_forest", "raptor_forest_c"):
            with self.subTest(asset=asset_id):
                recipe = recipes.load(asset_id)
                data = (ASSETS / "creatures" / asset_id / "lod0.glb").read_bytes()
                metrics, findings, _ = build.inspect_lod(recipe, data)
                self.assertEqual(findings, [])
                self.assertEqual((metrics["primitives"], metrics["materials"], metrics["textures"]), (1, 1, 3))
                self.assertEqual(metrics["aabb"]["min"][1], 0)
                self.assertAlmostEqual(metrics["aabb"]["max"][1],
                                       recipe["sections"]["anatomy"]["height_m"], places=3)
                signature, _ = topology.inspect(Glb(data))
                shared.add((signature, metrics["triangles"], metrics["bones"],
                            tuple(sorted((name, clip["seconds"]) for name, clip in metrics["animations"].items()))))
        self.assertEqual(len(shared), 1)

    def test_sr12_sr_raptors_publish_run_and_reactions_with_slide_free_speeds(self):
        document = registry.load()
        for asset_id in ("raptor_forest_a", "raptor_forest", "raptor_forest_c"):
            with self.subTest(asset=asset_id):
                entry = document["assets"][asset_id]
                self.assertEqual(entry["animations"], {"idle": "Idle", "walk": "Walk", "attack": "Attack",
                                                       "run": "Run", "hit": "Hit", "death": "Death",
                                                       "attack_low": "AttackLow"})
                self.assertEqual(entry["locomotion_mm_per_s"], {"walk": 1400, "run": 3000})
                data = (ASSETS / "creatures" / asset_id / "lod0.glb").read_bytes()
                _, findings, _ = build.inspect_lod(recipes.load(asset_id), data)
                self.assertEqual(findings, [])
                metrics, _, _ = build.inspect_lod(recipes.load(asset_id), data)
                seconds = {name: clip["seconds"] for name, clip in metrics["animations"].items()}
                # Idle, Walk and Attack keep the family timing gameplay already uses.
                self.assertEqual((seconds["Idle"], seconds["Walk"], seconds["Attack"]), (2.4, 1.0, 0.8))
                self.assertEqual(seconds["Run"], 0.7333)
                self.assertEqual(seconds["AttackLow"], 0.7)

    def test_art003_i05_uv_overlap_rejects_shared_interior_and_accepts_a_diagonal_seam(self):
        def triangle(*corners):
            return [(corner, index) for index, corner in enumerate(corners)]

        first = triangle((0, 0), (16, 0), (16, 16))
        second = triangle((0, 0), (16, 16), (0, 16))
        overlapping = triangle((8, 4), (20, 6), (12, 15))
        self.assertFalse(_contains_overlap([first, second]))
        self.assertTrue(_contains_overlap([first, overlapping]))
