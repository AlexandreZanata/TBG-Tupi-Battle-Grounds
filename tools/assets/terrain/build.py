"""Build the terrain texture library: bake in Blender, process on the host,
publish stacked PNG arrays and the manifest (docs/assets/TERRAIN-TEXTURES.md).
"""

import hashlib
import json
import subprocess
from pathlib import Path

import numpy as np

from . import maps

TOOLS = Path(__file__).resolve().parents[1]
REPO = TOOLS.parents[1]
SOURCE = REPO / "asset_source" / "terrain"
OUTPUT = REPO / "assets" / "terrain"
WORK = REPO / ".local" / "asset-factory" / "terrain"
LAYERS = ("grass", "forest_soil", "dirt_path", "wet_soil")
PROPOSALS = ("a", "b", "c")
GENERATOR_VERSION = "0.3.0"
SCHEMA_VERSION = 1
LAYER_SIZE_PX = 1024
# The client blends layers by weight plus scaled height (height blending);
# these defaults reproduce the previews.
BLEND = {"height_scale": 0.55, "depth": 0.18}
FILES = ("albedo_height", "normal", "orm")


def recipe(proposal):
    path = SOURCE / f"proposal_{proposal}.json"
    return path, json.loads(path.read_text(encoding="utf-8"))


def bake(proposal, blender_run=None):
    """Run the headless Blender Cycles 3D-scattered bake for one proposal."""
    WORK.mkdir(parents=True, exist_ok=True)
    path, _ = recipe(proposal)
    out = WORK / f"{proposal}.npz"
    if blender_run is None:
        from factory import blender
        blender_run = blender.run
    blender_run(TOOLS / "terrain" / "cycles_3d_bake.py", [path, out], WORK / f"bake-{proposal}.log", 1500)
    with np.load(out) as data:
        return {key: data[key].astype(np.float64) for key in data.files}


def levels(field, low=0.5, high=99.5):
    """Stretch a field to 0..1 between robust percentiles."""
    lo, hi = np.percentile(field, (low, high))
    return np.clip((field - lo) / max(hi - lo, 1e-6), 0.0, 1.0)


def process_layer(layer, params, raw, size):
    """One layer's (albedo_height RGBA, normal RGB, orm RGB) as uint8 arrays."""
    albedo = maps.linear_to_srgb(raw[f"{layer}_albedo"])
    low, high = params["height"]
    pixel_m = params["tiling_m"] / size
    if f"{layer}_height" in raw:
        height = levels(raw[f"{layer}_height"])
        stored_height = low + (high - low) * height
        n_macro = maps.normal_from_height(height * params["amplitude_m"], pixel_m)
        n_3d = raw[f"{layer}_normal"] * 2.0 - 1.0
        normal = n_3d * 0.78 + n_macro * 0.22
        normal[..., 2] = np.maximum(normal[..., 2], 0.12)
        normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-8)
        ao_3d = np.clip(raw[f"{layer}_ao"], 0.25, 1.0)
        ao_h = maps.occlusion_from_height(height)
        occlusion = np.clip(ao_3d * 0.68 + ao_h * 0.32, 0.38, 1.0)
        roughness = np.clip(raw[f"{layer}_roughness"], 0.08, 0.98)
    else:
        fields = raw[f"{layer}_fields"]
        height = levels(fields[..., 0])
        stored_height = low + (high - low) * height
        normal = maps.normal_from_height(height * params["amplitude_m"], pixel_m)
        occlusion = maps.occlusion_from_height(height)
        roughness = np.clip(fields[..., 1], 0.0, 1.0)
    albedo_height = np.concatenate((maps.to_bytes(albedo), maps.to_bytes(stored_height)[..., None]), axis=-1)
    normal_bytes = maps.to_bytes(normal * 0.5 + 0.5)
    orm = maps.to_bytes(np.stack((occlusion, roughness, np.zeros_like(roughness)), axis=-1))
    return {"albedo_height": albedo_height, "normal": normal_bytes, "orm": orm}


def process(proposal, raw):
    _, document = recipe(proposal)
    size = document["size_px"]
    per_layer = [process_layer(layer, document["layers"][layer], raw, size) for layer in LAYERS]
    return {name: maps.stack([layer[name] for layer in per_layer]) for name in FILES}


def publish(proposal, images):
    directory = OUTPUT / proposal.upper()
    directory.mkdir(parents=True, exist_ok=True)
    records = {}
    for name in FILES:
        data = maps.png_bytes(images[name])
        path = directory / f"{name}.png"
        path.write_bytes(data)
        height, width, channels = images[name].shape
        records[name] = {
            "path": f"terrain/{proposal.upper()}/{name}.png",
            "sha256": hashlib.sha256(data).hexdigest(),
            "bytes": len(data),
            "width": width,
            "height": height,
            "channels": channels,
            "color_space": "srgb_rgb_linear_alpha" if name == "albedo_height" else "linear",
        }
    return records


def blender_version():
    try:
        from factory import blender
        return blender.version(blender.locate())
    except Exception:  # noqa: BLE001 - provenance only
        output = subprocess.run(["blender", "--version"], capture_output=True, text=True, check=False).stdout
        return output.split("\n", 1)[0].replace("Blender ", "").split(" ")[0]


def manifest_entry(proposal, records):
    path, document = recipe(proposal)
    return {
        "description": document["description"],
        "files": records,
        "tiling_m": {layer: document["layers"][layer]["tiling_m"] for layer in LAYERS},
        "height_range": {layer: document["layers"][layer]["height"] for layer in LAYERS},
        "recipe": {
            "path": str(path.relative_to(REPO)),
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        },
        "seed": document["seed"],
    }


def write_manifest(entries):
    path = OUTPUT / "manifest.json"
    previous = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {"proposals": {}}
    proposals = dict(previous.get("proposals", {}))
    proposals.update(entries)
    document = {
        "schema_version": SCHEMA_VERSION,
        "generator": {"name": "tools/assets/terrain", "version": GENERATOR_VERSION,
                      "blender": blender_version()},
        "layer_order": list(LAYERS),
        "layer_size_px": LAYER_SIZE_PX,
        "stacking": "vertical, layer 0 at the top of the image",
        "normal_convention": "OpenGL: +X image right, +Y image top (green up), +Z out of the surface",
        "channels": {
            "albedo_height": "RGB sRGB base color without lighting; A linear height 0..1",
            "normal": "RGB linear tangent-space normal, encoded n * 0.5 + 0.5",
            "orm": "R ambient occlusion, G roughness, B metallic (always 0), linear",
        },
        "blend": BLEND,
        "default_proposal": "A",
        "proposals": dict(sorted(proposals.items())),
    }
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return path


def build(proposals=PROPOSALS, reuse_bake=False):
    entries = {}
    for proposal in proposals:
        cached = WORK / f"{proposal}.npz"
        if reuse_bake and cached.exists():
            with np.load(cached) as data:
                raw = {key: data[key].astype(np.float64) for key in data.files}
        else:
            raw = bake(proposal)
        images = process(proposal, raw)
        entries[proposal.upper()] = manifest_entry(proposal, publish(proposal, images))
    from . import stone
    stone.publish(reuse_bake=reuse_bake)
    return write_manifest(entries), entries
