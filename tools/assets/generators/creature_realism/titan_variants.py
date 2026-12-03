"""Generate paint-only titan variants from the finished UV atlas; geometry and all other PBR maps stay shared."""

from pathlib import Path

import bpy
import numpy as np

PALETTES = {
    "ancestral_brontosaurus": {
        "ancient_forest": None,
        "stoneback": ((0.037, 0.044, 0.045), (0.345, 0.355, 0.331), (0.72, 0.65, 0.54)),
        "ancestral_titan": (
            (0.018, 0.025, 0.024),
            (0.175, 0.162, 0.116),
            (0.58, 0.47, 0.31),
        ),
    },
    "tyrannosaurus_rex": {
        "primeval_forest": None,
        "crimson_predator": (
            (0.053, 0.021, 0.020),
            (0.365, 0.141, 0.093),
            (0.72, 0.51, 0.31),
        ),
        "obsidian_rex": (
            (0.015, 0.019, 0.026),
            (0.125, 0.136, 0.139),
            (0.51, 0.40, 0.29),
        ),
    },
}


def export(asset_id, meshes, output):
    for lod, mesh in meshes:
        mat = mesh.data.materials[0]
        node = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        source = node.inputs["Base Color"].links[0].from_node.image
        w, h = source.size
        raw = np.empty(w * h * 4, np.float32)
        source.pixels.foreach_get(raw)
        rgb = raw.reshape(-1, 4)[:, :3]
        luma = rgb @ np.array([0.2126, 0.7152, 0.0722], np.float32)
        # Protect pale dentin and dark pupils. Preserve local luminance around each
        # point of the three-stop ramp so skin pores and limb creases survive.
        stops = np.array([0.018, 0.29, 0.66])
        keep = np.clip((luma - 0.56) * 7, 0, 1) + np.clip((0.046 - luma) * 12, 0, 1)
        for name, palette in PALETTES[asset_id].items():
            if palette is None:
                continue
            painted = np.stack(
                [np.interp(luma, stops, [p[c] for p in palette]) for c in range(3)],
                axis=1,
            )
            pixels = np.ones((len(luma), 4), np.float32)
            pixels[:, :3] = np.clip(
                painted * (1 - keep[:, None]) + rgb * keep[:, None], 0, 1
            )
            image = bpy.data.images.new(
                f"{name}_lod{lod}", width=w, height=h, alpha=False
            )
            image.colorspace_settings.name = "sRGB"
            image.pixels.foreach_set(pixels.ravel())
            folder = Path(output) / "skins"
            folder.mkdir(exist_ok=True)
            image.filepath_raw = str(folder / f"{name}_lod{lod}.png")
            image.file_format = "PNG"
            image.save()
            bpy.data.images.remove(image)
