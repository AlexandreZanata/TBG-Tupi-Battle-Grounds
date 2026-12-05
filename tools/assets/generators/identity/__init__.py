"""Living Identity canonical human `identity_human` (ADR-0044, ART-016).

The neutral survivor is built once and never remeshed per look: LOD 0 keeps the nine expression morphs,
LOD 1 is the distant tier, `mask.png` tints the neutral atlas, `layers.png` holds the overlay masks and
`identity.bin` the sparse shape targets and module anchors that the client bakes per look.
"""

from pathlib import Path

import numpy as np

import bpy

from exporters.gltf import export_glb
from generators.forest_kit.botanical_atlas import png_rgba_bytes

from . import canonical, lod, mask as tint_mask, targets

# The humanoid export: tangents for the normal map, morph positions only, modifiers left to the skin.
LOD0_EXPORT = {"export_tangents": True, "export_morph": True, "export_apply": False,
               "export_morph_normal": False, "export_morph_tangent": False}
LOD1_EXPORT = {"export_tangents": True}


def _srgb_to_linear(value):
    value = np.asarray(value, dtype=float)
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def _atlas_pixels(body):
    tree = body.active_material.node_tree
    shader = tree.nodes["Principled BSDF"]
    image = shader.inputs["Base Color"].links[0].from_node.image
    data = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    return data.reshape(image.size[1], image.size[0], 4)


def reference_colors(atlas, mask):
    """Median painted skin and lip colours (linear) where the mask selects them."""
    skin = (mask[..., 0] > 0.99) & (mask[..., 1] < 0.01) & (mask[..., 2] < 0.01) & (mask[..., 3] < 0.01)
    lips = mask[..., 2] > 0.99
    return {"height_m": 1.75,
            "skin_linear": [round(float(c), 5) for c in _srgb_to_linear(np.median(atlas[skin][:, :3], axis=0))],
            "lip_linear": [round(float(c), 5) for c in _srgb_to_linear(np.median(atlas[lips][:, :3], axis=0))]}


def build(recipe, out_dir):
    return export(canonical.build_survivor(recipe), out_dir)


def export(skin, out_dir):
    """Finish the built survivor and write lod0, lod1, mask.png and identity.bin into `out_dir`."""
    out_dir = Path(out_dir)
    body, _armature, _ground = canonical.finish()
    atlas_mask = tint_mask.atlas_mask(skin)
    reference = reference_colors(_atlas_pixels(body), atlas_mask)
    (out_dir / "mask.png").write_bytes(png_rgba_bytes(atlas_mask))
    applied = export_glb(out_dir / "lod0.glb", LOD0_EXPORT)
    lod.distant(out_dir / "lod0.glb", out_dir / "lod1.glb", lambda path: export_glb(path, LOD1_EXPORT))
    targets.write(out_dir, reference)
    return applied
