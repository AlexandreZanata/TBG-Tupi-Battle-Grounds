"""Creature Lab (Expansion 01): the 30 experimental species stay consistent with their pipeline."""

import ast
import importlib.util
import json
import unittest
from pathlib import Path

from generators.creature_lab import family, hide, species
from validators.glb import Glb

REPO = Path(__file__).resolve().parents[3]
GENERATORS = REPO / "tools" / "assets" / "generators"
# Feature -> the spec key that carries its numbers.
_FEATURE_CONFIG = {
    "osteoderms": "osteoderms", "shell": "shell", "feathers": "feathers", "masses": "masses",
    "muzzle": "muzzle", "ears": "ears", "saber_teeth": "sabers", "tusks": "tusks", "jaw_flange": "flange",
    "proboscis": "proboscis", "long_trunk": "long_trunk", "carapace": "carapace", "head_shield": "head_shield",
    "tail_rings": "tail_rings", "tail_club": "club", "tail_tuft": "tuft", "shell_horns": "shell_horns",
    "dorsal_spines": "spines", "scatter_osteoderms": "scatter", "wing_fingers": "wings", "sail_crest": "crest",
    "beak_keel": "keel", "plumage": "plumage", "hand_claws": "hand_claws"}
_HEAD_KEYS = {"length", "pitch", "depth", "width", "hinge_forward", "jaw_short", "chin",
              "eye_forward", "eye_up", "eye_radius", "snout_tip"}
_GIRTH_KEYS = {"hip", "belly", "chest", "back", "neck", "tail", "tail_aspect", "thigh", "shin", "meta", "toe", "arm"}
_PRODUCTION_PATTERNS = ("dapple", "mottle", "barred", "bands", "stripes")
# Production features that are flags read inside other masses and the shader, not `Body` methods.
_PRODUCTION_FLAGS = {"teeth", "scars"}


def _methods(path, class_name):
    tree = ast.parse(path.read_text())
    return {node.name for cls in tree.body if isinstance(cls, ast.ClassDef) and cls.name == class_name
            for node in cls.body if isinstance(node, ast.FunctionDef)}


def _lab_features():
    tree = ast.parse((GENERATORS / "creature_lab" / "body" / "__init__.py").read_text())
    names = set()
    for node in tree.body:
        if isinstance(node, ast.Assign) and node.targets[0].id in ("PRE_FEATURES", "POST_FEATURES"):
            names |= set(ast.literal_eval(node.value))
    return names


def _skeleton(spec):
    # paleo/body.py is pure numpy, but its package __init__ needs Blender: load the file itself.
    module_spec = importlib.util.spec_from_file_location("_paleo_body", GENERATORS / "paleo" / "body.py")
    module = importlib.util.module_from_spec(module_spec)
    module_spec.loader.exec_module(module)
    return module.Skeleton(spec)


def _sail_hits(glb):
    """Count lateral intersections above the skull, on a fixed y/z sample grid."""
    import numpy as np

    y, z = np.meshgrid(np.arange(1.083, 1.52, 0.007), np.arange(0.231, 0.922, 0.007))
    rows = np.column_stack((y.ravel(), z.ravel()))
    hits = np.zeros(len(rows), dtype=np.uint8)
    mesh, = glb.doc["meshes"]
    primitive, = mesh["primitives"]
    vertices = np.asarray(glb.accessor(primitive["attributes"]["POSITION"]))
    indices = np.asarray(glb.accessor(primitive["indices"])).reshape(-1, 3)
    for tri in vertices[indices][:, :, 1:]:
        lower, upper = tri.min(axis=0), tri.max(axis=0)
        if upper[0] < 1.08 or lower[0] > 1.52:
            continue
        near = np.flatnonzero(np.all((rows > lower) & (rows < upper), axis=1))
        a, b = tri[1] - tri[0], tri[2] - tri[0]
        det = a[0] * b[1] - a[1] * b[0]
        if abs(det) < 1e-10:
            continue
        delta = rows[near] - tri[0]
        u = (delta[:, 0] * b[1] - delta[:, 1] * b[0]) / det
        v = (a[0] * delta[:, 1] - a[1] * delta[:, 0]) / det
        hits[near[(u > 0) & (v > 0) & (u + v < 1.0)]] += 1
    return hits


class CreatureLabSpecies(unittest.TestCase):
    def test_tupandactylus_sail_remains_a_single_sheet_in_each_lod(self):
        # ART-003-I01 / ART-010-I01: a lateral ray above the weld must meet one
        # entry and one exit. An interior crease can be manifold and still fold.
        # Below 0.05% of rays may still double back at a bevel in a distant LOD.
        for lod in range(3):
            path = REPO / "assets" / "creatures" / "tupandactylus" / f"lod{lod}.glb"
            with self.subTest(lod=lod):
                hits = _sail_hits(Glb(path.read_bytes()))
                self.assertGreater((hits == 2).sum(), len(hits) * 0.60)
                self.assertLess(int((hits > 2).sum()), len(hits) * 0.0005)

    def test_thirty_species_in_six_lots_of_five(self):
        self.assertEqual(len(family.ALL_KEYS), 30)
        self.assertEqual([len(lot) for lot in family.LOTS.values()], [5] * 6)
        self.assertEqual(set(family.ALL_KEYS), set(species.SPECIES))
        self.assertEqual(len(set(family.ALL_KEYS)), 30)
        # Seeds follow the position in ALL_KEYS: the first 20 must keep theirs.
        self.assertEqual(family.ALL_KEYS[0], "unenlagia")
        self.assertEqual(family.ALL_KEYS[19], "borhyaena")

    def test_every_spec_matches_its_family_entry(self):
        for key in family.ALL_KEYS:
            spec, entry = species.SPECIES[key], family.SPECIES[key]
            with self.subTest(key=key):
                self.assertEqual(spec["plan"], entry["plan"])
                self.assertEqual(len(spec["tail"]), entry["tail"])
                self.assertEqual(set(spec["head"]), _HEAD_KEYS)
                self.assertTrue(_GIRTH_KEYS <= set(spec["girth"]))
                self.assertIn(spec["cover"], ("scale", "feather", "shell"))
                self.assertIn(spec["pattern"], _PRODUCTION_PATTERNS + hide.PATTERNS)
                self.assertTrue({"walk", "run"} <= entry["speeds"].keys())
                for name in ("PALETTES", "LENGTHS", "SCALE_MM", "SCALE_RELIEF"):
                    self.assertIn(key, getattr(family, name))

    def test_every_feature_exists_and_has_its_numbers(self):
        production = _methods(GENERATORS / "paleo" / "flesh.py", "Body") | _PRODUCTION_FLAGS
        lab = _lab_features()
        for key in family.ALL_KEYS:
            spec = species.SPECIES[key]
            with self.subTest(key=key):
                for feature in spec["features"]:
                    self.assertIn(feature, production | lab)
                    config = _FEATURE_CONFIG.get(feature)
                    if config:
                        self.assertIn(config, spec, f"{feature} needs {config}")
                if spec["pattern"] in hide.PATTERNS or set(spec["features"]) & lab:
                    self.assertIsInstance(spec.get("hide"), hide.Hide, "lab layers need a hide")

    def test_specs_are_authored_near_life_size(self):
        for key in family.ALL_KEYS:
            skeleton = _skeleton(species.SPECIES[key])
            with self.subTest(key=key):
                authored = float(skeleton.tail[-1][1] - skeleton.snout[1])
                self.assertAlmostEqual(family.LENGTHS[key] / authored, 1.0, delta=0.2)
                self.assertGreater(skeleton.hip_height, 0.0)

    def test_every_species_has_the_required_clip_core(self):
        for key in family.ALL_KEYS:
            with self.subTest(key=key):
                clips = set(family.clips(key).values())
                self.assertTrue({"Idle", "Walk", "Run", "Rest", "Feed", "LookAround",
                                 "Alert", "Hit", "Death"} <= clips)
                self.assertTrue(set(family.loops(key)) <= clips)
                self.assertIn("Rest", family.loops(key))

    def test_recipes_are_deterministic(self):
        for key in family.ALL_KEYS:
            with self.subTest(key=key):
                recipe = family.recipe_for(key)
                self.assertEqual(recipe["template"], f"paleo_{key}_v1")
                self.assertEqual(recipe["sections"]["anatomy"]["length_m"], family.LENGTHS[key])
                self.assertEqual(recipe, family.recipe_for(key, seed=recipe["seed"]))

    def test_published_recipes_resolve_to_the_lab_recipe(self):
        # ADR-0071: the factory builds a promoted species from its template defaults alone.
        from factory import recipes, templates

        for key in family.ALL_KEYS:
            with self.subTest(key=key):
                published = family.published_recipe(key)
                self.assertIn(published["template"], templates.TEMPLATES)
                self.assertEqual(published["definitions"], [{"kind": "creature", "id": key.replace("_", "-")}])
                written = REPO / "asset_source" / "creatures" / f"{key}.json"
                if not written.is_file():
                    continue
                self.assertEqual(json.loads(written.read_text()), published)
                resolved = recipes.load(key)
                self.assertEqual(resolved["sections"], family.recipe_for(key)["sections"])
                self.assertEqual(resolved["seed"], family.seed_for(key))

    def test_no_production_spec_carries_lab_layers(self):
        # `paleo/shading.py` only calls the lab layer for a spec with a `hide`.
        module_spec = importlib.util.spec_from_file_location("_paleo_species", GENERATORS / "paleo" / "species.py")
        module = importlib.util.module_from_spec(module_spec)
        module_spec.loader.exec_module(module)
        for key, spec in module.SPECIES.items():
            with self.subTest(key=key):
                self.assertNotIn("hide", spec)
                self.assertNotIn(spec["pattern"], hide.PATTERNS)

    def test_a_published_species_binds_its_own_definition_and_rig(self):
        # ADR-0071: a promoted species presents exactly its own content form.
        production = json.loads((REPO / "assets" / "registry.json").read_text())
        for key in family.ALL_KEYS:
            entry = production["assets"].get(key)
            if entry is None:
                continue
            with self.subTest(key=key):
                self.assertEqual(entry["definitions"], [{"kind": "creature", "id": key.replace("_", "-")}])
                self.assertEqual(entry["rig"], family.template_name(key))
                self.assertFalse(entry["placeholder"])
                self.assertEqual(entry["visual_review"], "pending")


if __name__ == "__main__":
    unittest.main()
