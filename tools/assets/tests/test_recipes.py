"""Recipe contract: declarative input only, bounded values, no code or paths (ART-013)."""

import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from factory import recipes
from factory.log import FactoryError


class RecipeContract(unittest.TestCase):
    def load(self, recipe, name="fixture_rig_probe"):
        with tempfile.TemporaryDirectory() as scratch:
            source = Path(scratch) / "asset_source"
            (source / "fixtures").mkdir(parents=True)
            (source / "fixtures" / f"{name}.json").write_text(json.dumps(recipe), encoding="ascii")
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


if __name__ == "__main__":
    unittest.main()
