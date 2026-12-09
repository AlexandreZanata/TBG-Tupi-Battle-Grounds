"""Blender entry for one Creature Lab species (run by creature_lab/build.py).

Usage: blender --background --factory-startup --python blender_build.py -- <key> <out dir>
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

import bpy  # noqa: E402
import random  # noqa: E402

from generators.creature_lab import build as lab_build  # noqa: E402
from generators.creature_lab import family  # noqa: E402


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    key, out_dir = args[0], Path(args[1])
    recipe = family.recipe_for(key)
    random.seed(recipe["seed"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    scene.render.fps = 30
    out_dir.mkdir(parents=True, exist_ok=True)
    lab_build(key, out_dir)
    print(f"creature_lab built {key} -> {out_dir}")


main()
