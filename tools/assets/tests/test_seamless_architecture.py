"""Seamless Frontier architecture kits: recipes, published LODs, mirrors and the layout helpers."""

import importlib.util
import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS, REPO_ROOT
from factory.templates import TEMPLATES
from generators.ancestral_arena.catalog import DESIGNS as ARENA_DESIGNS
from generators.outlaw_kit.catalog import DESIGNS as OUTLAW_DESIGNS
from validators import glb as glb_validator

KITS = (("arena_", "env_arena_kit_v1", ARENA_DESIGNS), ("outlaw_", "env_outlaw_kit_v1", OUTLAW_DESIGNS))
# Exact mirror pairs: the `_m` piece is the plain piece with local x negated.
MIRRORS = ("arena_stands_flank", "arena_stands_curve", "arena_stands_axis", "arena_barrier_quarter")


def _helper(name):
    spec = importlib.util.spec_from_file_location(name, REPO_ROOT / "tools" / "world" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _bounds(asset_id, lod="lod0"):
    entry = registry.load()["assets"][asset_id]
    glb = glb_validator.Glb((ASSETS / entry["lods"][lod]["path"]).read_bytes())
    world = glb.world_matrices()
    low, high = [1e9] * 3, [-1e9] * 3
    for index, node in enumerate(glb.nodes):
        if "mesh" not in node:
            continue
        for primitive in glb.doc["meshes"][node["mesh"]]["primitives"]:
            for point in glb.accessor(primitive["attributes"]["POSITION"]):
                p = glb_validator._apply(world[index], point)
                low = [min(a, b) for a, b in zip(low, p)]
                high = [max(a, b) for a, b in zip(high, p)]
    return low, high


class ArchitectureKits(unittest.TestCase):
    def test_art013_every_design_has_one_recipe_on_its_kit_template(self):
        for prefix, template, designs in KITS:
            self.assertIn(template, TEMPLATES)
            seen = {}
            for index, design in enumerate(designs):
                recipe = recipes.load(prefix + design)
                with self.subTest(asset=prefix + design):
                    self.assertEqual(recipe["template"], template)
                    self.assertEqual(recipe["sections"]["shape"]["design"], index)
                    self.assertFalse(recipe.get("placeholder", False))
                seen[recipe["sections"]["shape"]["design"]] = design
            self.assertEqual(len(seen), len(designs))

    def test_art010_i01_every_published_lod_passes_the_checks(self):
        assets = registry.load()["assets"]
        for prefix, _, designs in KITS:
            for design in designs:
                asset_id = prefix + design
                recipe = recipes.load(asset_id)
                lods = sorted(assets[asset_id]["lods"])
                self.assertGreaterEqual(len(lods), 2, asset_id)
                for lod, key in enumerate(lods):
                    with self.subTest(asset=asset_id, lod=key):
                        data = (ASSETS / assets[asset_id]["lods"][key]["path"]).read_bytes()
                        metrics, findings, _ = build.inspect_lod(recipe, data, lod)
                        self.assertEqual(findings, [])
                        self.assertEqual(metrics["materials"], 1)

    def test_mirrored_pieces_are_exact_x_mirrors(self):
        for asset_id in MIRRORS:
            with self.subTest(asset=asset_id):
                low, high = _bounds(asset_id)
                m_low, m_high = _bounds(asset_id + "_m")
                # Each closed shell carries a sub-millimetre weld-guard jitter, so allow 5 mm.
                self.assertAlmostEqual(m_low[0], -high[0], delta=0.005)
                self.assertAlmostEqual(m_high[0], -low[0], delta=0.005)
                for axis in (1, 2):
                    self.assertAlmostEqual(m_low[axis], low[axis], delta=0.005)
                    self.assertAlmostEqual(m_high[axis], high[axis], delta=0.005)


class LayoutHelpers(unittest.TestCase):
    def test_coliseum_passes_the_arena_rules_in_both_modes(self):
        arena = _helper("arena_kit_layout")
        assets = registry.load()["assets"]
        for mode in ("open", "sealed"):
            for footprints in ("box", "span"):
                with self.subTest(mode=mode, footprints=footprints):
                    self.assertTrue(arena.check((0, 400), mode, footprints))
            with self.subTest(mode=mode):
                layout = arena.coliseum((0, 400), mode)
                self.assertLessEqual(len(layout["obstacles"]), 90)
                for structure in layout["structures"]:
                    self.assertIn(structure["asset_id"], assets)
                    self.assertIn(structure["kind"], ("building", "fence", "gate", "prop"))
        for asset_id, width, depth in arena.forecourt_pieces():
            self.assertIn(asset_id, assets)
            self.assertGreater(width, 0)
            self.assertGreater(depth, 0)

    def test_outlaw_quarters_pass_for_every_org_and_heading(self):
        outlaw = _helper("outlaw_kit_layout")
        assets = registry.load()["assets"]
        for org in outlaw.ORGS:
            for yaw in (0, 90, 180, -90):
                with self.subTest(org=org, yaw=yaw):
                    self.assertTrue(outlaw.check(org, (1200, -3400), yaw))
            for structure in outlaw.quarter(org)["structures"]:
                self.assertIn(structure["asset_id"], assets)


if __name__ == "__main__":
    unittest.main()
