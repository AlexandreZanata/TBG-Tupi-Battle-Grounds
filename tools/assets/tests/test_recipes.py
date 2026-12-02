"""Recipe contract: declarative input only, bounded values, no code or paths (ART-013)."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from factory import recipes
from factory.log import FactoryError


class RecipeContract(unittest.TestCase):
    def load(self, recipe, name="fixture_rig_probe", directory="fixtures"):
        with tempfile.TemporaryDirectory() as scratch:
            source = Path(scratch) / "asset_source"
            (source / directory).mkdir(parents=True)
            (source / directory / f"{name}.json").write_text(json.dumps(recipe), encoding="ascii")
            with mock.patch.object(recipes, "ASSET_SOURCE", source):
                return recipes.load(name)

    def base(self, **changes):
        recipe = {"schema_version": 1, "id": "fixture_rig_probe", "template": "probe_rig_v1", "seed": 7}
        recipe.update(changes)
        return recipe

    def test_art013_i02_defaults_resolve_and_the_source_hash_is_recorded(self):
        resolved = self.load(self.base())
        self.assertEqual(resolved["sections"]["dimensions"]["segment_length_m"], 0.5)
        self.assertEqual(resolved["type"], "fixture")
        self.assertEqual(len(resolved["source"]["sha256"]), 64)

    def test_art013_i02_out_of_range_and_unknown_parameters_are_rejected(self):
        for section in ({"segment_length_m": 4.0}, {"segment_length_m": "0.5"}, {"radius_m": 0.1}):
            with self.assertRaises(FactoryError) as caught:
                self.load(self.base(dimensions=section))
            self.assertEqual(caught.exception.code, "recipe.invalid")

    def test_art013_i03_a_recipe_cannot_name_code_paths_or_unknown_templates(self):
        for recipe in (self.base(script="os.system('true')"), self.base(template="../generators/evil"),
                       self.base(id="another_id"), self.base(seed=-1), self.base(schema_version=2)):
            with self.assertRaises(FactoryError) as caught:
                self.load(recipe)
            self.assertEqual(caught.exception.code, "recipe.invalid")

    def test_every_committed_recipe_loads(self):
        self.assertIn("fixture_orientation_probe", recipes.all_ids())
        for asset_id in recipes.all_ids():
            self.assertEqual(recipes.load(asset_id)["id"], asset_id)

    def test_survivor_styles_preserve_the_original_and_reject_ambiguous_variants(self):
        name = "study_rider"
        recipe = self.base(id=name, template="humanoid_base_v1")
        original = self.load(recipe, name, "characters")
        self.assertEqual(original["sections"]["anatomy"]["survivor"], 0)
        for style in (1, 2, 3):
            with self.subTest(style=style):
                variant = self.load(dict(recipe, anatomy={"survivor": style}), name, "characters")
                self.assertEqual(variant["sections"]["anatomy"]["survivor"], style)
        for anatomy in ({"survivor": 1.5}, {"survivor": 4}, {"face_width": 1.5}):
            with self.subTest(anatomy=anatomy), self.assertRaises(FactoryError) as caught:
                self.load(dict(recipe, anatomy=anatomy), name, "characters")
            self.assertEqual(caught.exception.code, "recipe.invalid")


if __name__ == "__main__":
    unittest.main()
