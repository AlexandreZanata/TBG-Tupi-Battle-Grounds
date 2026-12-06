"""Regional ancestral gateways keep the original gateway's anchors, road, veil, jewels and plaque."""

import unittest

from factory import build, recipes, registry
from factory.paths import ASSETS
from factory.templates import TEMPLATES
from validators import glb as glb_validator

GATEWAYS = ("gateway_forest_roots", "gateway_basin_basalt", "gateway_highlands_monolith")
LODS = ("lod0", "lod1", "lod2", "lod3")
# glTF space: +X across the road, +Y up, +Z toward the approach.
# Half the 8.1 m road plus a margin for the veil's edges behind the pylons.
CLEAR_HALF_M = 4.2
INSCRIPTION = {"x": (5.66 - 1.2, 5.66 + 1.2), "y": (1.39 - 0.22, 1.39 + 0.22), "front": 1.30}
JEWELS = ((-5.35, 3.24), (5.50, 2.78))


def _points(data):
    glb = glb_validator.Glb(data)
    world = glb.world_matrices()
    for index, node in enumerate(glb.nodes):
        if "mesh" not in node:
            continue
        for primitive in glb.doc["meshes"][node["mesh"]]["primitives"]:
            for point in glb.accessor(primitive["attributes"]["POSITION"]):
                yield glb_validator._apply(world[index], point)


def _published(asset_id, lod):
    entry = registry.load()["assets"][asset_id]
    return (ASSETS / entry["lods"][lod]["path"]).read_bytes()


class RegionalGateways(unittest.TestCase):
    def test_art011_i01_every_gateway_template_keeps_the_original_markers(self):
        original = TEMPLATES["env_ancestral_gateway_ruin"]["markers"]
        for asset_id in GATEWAYS:
            with self.subTest(asset=asset_id):
                recipe = recipes.load(asset_id)
                self.assertEqual(recipe["type"], "environment")
                self.assertEqual(TEMPLATES[recipe["template"]]["markers"], original)

    def test_art010_i01_every_lod_passes_the_published_checks(self):
        assets = registry.load()["assets"]
        for asset_id in GATEWAYS:
            recipe = recipes.load(asset_id)
            self.assertEqual(sorted(assets[asset_id]["lods"]), list(LODS))
            for lod, key in enumerate(LODS):
                with self.subTest(asset=asset_id, lod=key):
                    metrics, findings, _ = build.inspect_lod(recipe, _published(asset_id, key), lod)
                    self.assertEqual(findings, [])
                    self.assertLessEqual(metrics["materials"], 2)
                    self.assertLessEqual(metrics["primitives"], 2)
                    low, high = metrics["aabb"]["min"], metrics["aabb"]["max"]
                    self.assertLessEqual(high[0] - low[0], 16.0)
                    self.assertLessEqual(high[1], 7.5)
                    self.assertLessEqual(high[2] - low[2], 4.0)

    def test_road_and_veil_stay_clear_and_open_to_the_sky(self):
        for asset_id in GATEWAYS:
            for key in LODS:
                with self.subTest(asset=asset_id, lod=key):
                    for x, y, _ in _points(_published(asset_id, key)):
                        # Only flush paving may lie between the pylons; nothing stands, spans or hangs there,
                        # so the >= 8.1 m road is open to the sky and the veil is framed only by the pylons.
                        self.assertFalse(abs(x) < CLEAR_HALF_M and y > 0.0, (x, y))

    def test_lettering_and_jewels_are_never_occluded(self):
        for asset_id in GATEWAYS:
            for key in LODS:
                with self.subTest(asset=asset_id, lod=key):
                    board = False
                    for x, y, z in _points(_published(asset_id, key)):
                        inside = INSCRIPTION["x"][0] <= x <= INSCRIPTION["x"][1] and \
                            INSCRIPTION["y"][0] <= y <= INSCRIPTION["y"][1]
                        self.assertFalse(inside and z > INSCRIPTION["front"], (x, y, z))
                        # The 2.55 x 0.48 m board's corners lie just outside the 2.4 x 0.44 m lettering area.
                        board |= 4.3 < x < 7.0 and 1.1 < y < 1.7 and abs(z - 1.295) < 0.002
                        for jx, jy in JEWELS:
                            self.assertFalse(abs(x - jx) < 0.38 and abs(y - jy) < 0.45 and z > 1.0, (x, y, z))
                    self.assertTrue(board, "the inscription board must sit just behind the lettering")
