"""Export an isolated art direction or density study through the same humanoid builder as the Factory."""

import argparse
import json
import random
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from exporters.gltf import export_glb
from factory.build import _lock
from factory.recipes import load
from generators import humanoid

# Read-only overrides for art direction. None of these files enter the Asset Registry.
STUDIES = {
    "A": ({}, {}),
    "B": (
        {
            "survivor": 2,
            "shoulder_scale": 1.12,
            "hip_scale": 1.05,
            "build": 1.15,
            "muscularity": 0.83,
            "face_width": 1.05,
            "jaw_width": 1.12,
            "nose_length": 1.07,
        },
        {
            "tunic": (0.46, 0.20, 0.13),
            "skin": (0.49, 0.32, 0.22),
            "pattern": (0.78, 0.56, 0.27),
            "leather": (0.24, 0.17, 0.12),
            "paint": (0.40, 0.15, 0.105),
        },
    ),
    "C": (
        {
            "survivor": 3,
            "shoulder_scale": 0.92,
            "hip_scale": 0.96,
            "build": 0.89,
            "muscularity": 0.38,
            "face_width": 0.94,
            "jaw_width": 0.90,
            "nose_length": 1.15,
        },
        {
            "tunic": (0.32, 0.36, 0.19),
            "skin": (0.62, 0.42, 0.26),
            "pattern": (0.64, 0.52, 0.24),
            "leather": (0.28, 0.19, 0.13),
            "paint": (0.35, 0.24, 0.12),
        },
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("direction", choices=STUDIES)
    parser.add_argument("output", type=Path)
    parser.add_argument("--experimental", action="store_true")
    parser.add_argument("--record-sculpt", action="store_true")
    parser.add_argument(
        "--palette-study",
        action="store_true",
        help="Preview the torso projection at 512 px. The anatomical mesh and facial atlas use the same production settings.",
    )
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])
    recipe = load("human_base")
    shape, palette = STUDIES[args.direction]
    recipe["sections"]["anatomy"].update(shape)
    for material, rgb in palette.items():
        for channel, value in zip("rgb", rgb):
            recipe["sections"]["appearance"][material + "_" + channel] = value
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "study-recipe.json").write_text(json.dumps(recipe, indent=2) + "\n")
    random.seed(recipe["seed"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.render.fps = 30
    if args.palette_study:
        humanoid.shading.COLOR_SIZE = 512
        humanoid.SCULPT_VOXEL = 0.005
    with _lock():
        build_study(args, recipe)


def build_study(args, recipe):
    humanoid.build(
        recipe,
        10000 if args.experimental else None,
        args.output / "sculpt.ply" if args.record_sculpt else None,
    )
    export_glb(args.output / "lod0.glb", {"export_tangents": True})


if __name__ == "__main__":
    main()
