"""Generate seamless 1024 px shared bedrock and roost gravel via Blender Cycles 3D bake."""

import json
from pathlib import Path

import numpy as np

from . import build as terrain_build
from . import maps

LAYERS = ("bedded_rock", "nest_gravel")
PARAMS = {
    "bedded_rock": {"tiling_m": 2.75, "amplitude_m": 0.047, "height": [0.08, 0.94]},
    "nest_gravel": {"tiling_m": 2.75, "amplitude_m": 0.036, "height": [0.10, 0.90]},
}


def bake(blender_run=None):
    """Run Blender Cycles 3D bake for the shared geological layers."""
    terrain_build.WORK.mkdir(parents=True, exist_ok=True)
    out = terrain_build.WORK / "stone.npz"
    if blender_run is None:
        from factory import blender
        blender_run = blender.run
    blender_run(
        terrain_build.TOOLS / "terrain" / "cycles_3d_bake.py",
        ["stone", out, "--stone"],
        terrain_build.WORK / "bake-stone.log",
        1500,
    )
    with np.load(out) as data:
        return {key: data[key].astype(np.float64) for key in data.files}


def publish(reuse_bake=False):
    cached = terrain_build.WORK / "stone.npz"
    if reuse_bake and cached.exists():
        with np.load(cached) as data:
            raw = {key: data[key].astype(np.float64) for key in data.files}
    else:
        raw = bake()
    size = terrain_build.LAYER_SIZE_PX
    per_layer = [terrain_build.process_layer(name, PARAMS[name], raw, size) for name in LAYERS]
    images = {key: maps.stack([item[key] for item in per_layer]) for key in terrain_build.FILES}
    records = terrain_build.publish("stone", images)
    manifest = {
        "seed": 904226,
        "layer_order": list(LAYERS),
        "layer_size_px": size,
        "tiling_m": 2.75,
        "files": records,
    }
    path = Path(__file__).resolve().parents[3] / "assets/terrain/STONE/manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    publish()
