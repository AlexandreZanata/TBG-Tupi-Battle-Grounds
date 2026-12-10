"""ART-007-I05, ART-009-I01 and ART-010-I03: a coat changes the skin atlas alone."""

from contextlib import redirect_stdout
from io import BytesIO, StringIO
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from PIL import Image

from cli import cmd_build
from factory.build import inspect_lod
from factory.recipes import load
from generators.creature_realism.mount_coats import _replace_atlas
from validators.glb import Glb


ROOT = Path(__file__).resolve().parents[3]


def embedded_view(glb, view):
    start = view.get("byteOffset", 0)
    return glb.bin[start:start + view["byteLength"]]


class TitanCoatTests(unittest.TestCase):
    def test_cli_build_lists_canonical_mount_before_requested_dependent_coat(self):
        args = SimpleNamespace(changed=False, force=True, ids=["brontosaurus_clay", "brontosaurus_mount"])
        with patch("cli.build.build", return_value=("built", None)) as build, redirect_stdout(StringIO()):
            self.assertEqual(cmd_build(args), 0)
        self.assertEqual([call.args[0] for call in build.call_args_list],
                         ["brontosaurus_mount", "brontosaurus_clay"])

    def test_coats_preserve_rig_animations_and_other_baked_maps(self):
        for canonical, coat in (
            ("tyrannosaurus_mount", "tyrannosaurus_russet"),
            ("brontosaurus_mount", "brontosaurus_clay"),
        ):
            with self.subTest(coat=coat):
                # The distant GLB keeps the rig and material layout of LOD0.
                source = (ROOT / "assets/creatures" / canonical / "lod2.glb").read_bytes()
                recipe = load(coat)
                painted = _replace_atlas(source, recipe["sections"]["appearance"])
                original, derived = Glb(source), Glb(painted)
                for key in ("accessors", "animations", "materials", "meshes", "nodes", "skins"):
                    self.assertEqual(original.doc[key], derived.doc[key])
                altered = []
                for a, b in zip(original.doc["bufferViews"], derived.doc["bufferViews"], strict=True):
                    before, after = embedded_view(original, a), embedded_view(derived, b)
                    if before != after:
                        altered.append((before, after))
                self.assertEqual(len(altered), 1)
                before, after = altered[0]
                with Image.open(BytesIO(before)) as image_a, Image.open(BytesIO(after)) as image_b:
                    self.assertEqual(image_a.size, image_b.size)
                self.assertEqual(inspect_lod(recipe, painted, 2)[1], [])
