"""Paint-only lifetime variants (ADR-0042): recolor the baked atlas, share geometry and other maps.

The client (`game/titan_skins.rs`, `assets/creatures/titan_skins.json`) cycles the
embedded palette and these atlases by spawn generation, the same for every
observer and LOD. A variant never follows genes or stats.
"""

from pathlib import Path

import bpy
import numpy as np

# Two extra palettes per species: (dark, mid, light) linear stops for the luminance remap.
PALETTES = {
    "gasparinisaura": {"fern_dapple": ((0.020, 0.030, 0.016), (0.14, 0.20, 0.09), (0.55, 0.58, 0.38)),
                       "dry_season": ((0.030, 0.022, 0.014), (0.26, 0.18, 0.09), (0.70, 0.60, 0.42))},
    "jakapil": {"umber_plate": ((0.020, 0.015, 0.011), (0.17, 0.11, 0.065), (0.58, 0.46, 0.32)),
                "lichen_plate": ((0.018, 0.022, 0.016), (0.16, 0.18, 0.12), (0.56, 0.56, 0.42))},
    "buitreraptor": {"dusk_plumage": ((0.012, 0.012, 0.016), (0.10, 0.10, 0.12), (0.62, 0.58, 0.52)),
                     "rufous_plumage": ((0.030, 0.012, 0.008), (0.30, 0.12, 0.05), (0.76, 0.58, 0.40))},
    "mussaurus": {"grey_giant": ((0.022, 0.022, 0.020), (0.18, 0.17, 0.15), (0.62, 0.58, 0.50)),
                  "moss_back": ((0.016, 0.022, 0.012), (0.14, 0.17, 0.08), (0.58, 0.56, 0.38))},
    "bauruemys": {"riverstone": ((0.018, 0.018, 0.016), (0.15, 0.14, 0.12), (0.58, 0.55, 0.45)),
                  "algae_shell": ((0.012, 0.020, 0.012), (0.08, 0.14, 0.07), (0.48, 0.54, 0.34))},
    "campinasuchus": {"red_bank": ((0.030, 0.012, 0.008), (0.30, 0.13, 0.06), (0.74, 0.56, 0.38)),
                      "ash_bank": ((0.018, 0.018, 0.017), (0.17, 0.16, 0.14), (0.62, 0.58, 0.50))},
    "austroraptor": {"storm_plumage": ((0.010, 0.012, 0.016), (0.07, 0.09, 0.12), (0.50, 0.54, 0.58)),
                     "ochre_plumage": ((0.028, 0.016, 0.008), (0.26, 0.16, 0.06), (0.72, 0.60, 0.40))},
    "stegouros": {"slate_armor": ((0.016, 0.017, 0.018), (0.14, 0.14, 0.14), (0.54, 0.52, 0.48)),
                  "rust_armor": ((0.030, 0.014, 0.008), (0.26, 0.13, 0.06), (0.68, 0.52, 0.36))},
    "secernosaurus": {"reed_stripe": ((0.016, 0.020, 0.010), (0.15, 0.18, 0.08), (0.66, 0.64, 0.42)),
                      "clay_stripe": ((0.030, 0.018, 0.012), (0.28, 0.16, 0.09), (0.74, 0.62, 0.48))},
    "aucasaurus": {"ash_hunter": ((0.012, 0.012, 0.012), (0.12, 0.11, 0.10), (0.52, 0.48, 0.42)),
                   "ember_hunter": ((0.030, 0.010, 0.006), (0.32, 0.10, 0.04), (0.74, 0.50, 0.32))},
    "aucasaurus_alpha": {"obsidian_alpha": ((0.006, 0.006, 0.008), (0.06, 0.06, 0.07), (0.42, 0.38, 0.34)),
                         "scarlet_alpha": ((0.024, 0.006, 0.004), (0.24, 0.05, 0.02), (0.66, 0.40, 0.26))},
}


def export(asset_id, meshes, output):
    """Write `skins/<palette>_lod<i>.png` for every LOD; returns the manifest paths per palette."""
    folder = Path(output) / "skins"
    folder.mkdir(exist_ok=True)
    manifest = {name: [] for name in PALETTES[asset_id]}
    for lod, mesh in meshes:
        material = mesh.data.materials[0]
        node = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        source = node.inputs["Base Color"].links[0].from_node.image
        width, height = source.size
        raw = np.empty(width * height * 4, np.float32)
        source.pixels.foreach_get(raw)
        rgb = raw.reshape(-1, 4)[:, :3]
        luma = rgb @ np.array([0.2126, 0.7152, 0.0722], np.float32)
        # Keep pale teeth and eye glints and dark pupils; recolor the hide through a three-stop ramp.
        stops = np.array([0.015, 0.22, 0.62])
        keep = np.clip((luma - 0.60) * 7, 0, 1) + np.clip((0.02 - luma) * 30, 0, 1)
        for name, palette in PALETTES[asset_id].items():
            painted = np.stack([np.interp(luma, stops, [stop[c] for stop in palette]) for c in range(3)], axis=1)
            pixels = np.ones((len(luma), 4), np.float32)
            pixels[:, :3] = np.clip(painted * (1 - keep[:, None]) + rgb * keep[:, None], 0, 1)
            image = bpy.data.images.new(f"{name}_lod{lod}", width=width, height=height, alpha=False)
            image.colorspace_settings.name = "sRGB"
            image.pixels.foreach_set(pixels.ravel())
            path = folder / f"{name}_lod{lod}.png"
            image.filepath_raw = str(path)
            image.file_format = "PNG"
            image.save()
            bpy.data.images.remove(image)
            manifest[name].append(f"creatures/{asset_id}/skins/{name}_lod{lod}.png")
    return manifest
