"""Shared LOD driver: paint the family maps once, then mesh, dress and export every level.

The plant skeleton comes from the recipe seed alone, so every LOD shares one structure and
the client can cross-fade levels without popping branches. Each level is exported by this
package (`lod0.glb` ... ) as the factory's self-exporting builders require.
"""

from pathlib import Path

import bpy

from exporters.gltf import export_glb

from .materials import plant_material
from .textures import downsize, to_images

EXPORT_OVERRIDES = {"export_tangents": True, "export_extras": True}
WOOD_PARTS_TALL = 2.0


def _sizes(base, lod):
    return max(64, base >> lod)


def _scene(recipe, family, plant, foliage, bark, lod):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    wood, canopy = plant.mesh(lod)
    asset = recipe["id"]
    spec = family.SPEC
    # Wood-only plants (dead snags) paint no foliage and mesh no canopy.
    if canopy is not None:
        leaf_images = to_images(downsize(foliage, _sizes(spec["atlas_px"], lod)), f"{asset}_canopy")
        leaf_material = plant_material(f"{asset} canopy", leaf_images, spec["canopy_parts"], spec["wind"], cutout=True)
    if wood is not None:
        trunk = plant.trunk if plant.height >= WOOD_PARTS_TALL else None
        wood_images = to_images(downsize(bark, _sizes(spec["bark_px"], lod)), f"{asset}_wood")
        # Families may hold their structure still while the canopy sways (`wood_wind`).
        wood_material = plant_material(f"{asset} wood", wood_images, spec["wood_parts"],
                                       spec.get("wood_wind", spec["wind"]), cutout=False, trunk=trunk)
        wood.to_object(f"{asset}_wood", wood_material, root)
    if canopy is not None:
        canopy.to_object(f"{asset}_canopy", leaf_material, root)


def builder(family):
    """Return the factory entry point `build(recipe, out_dir)` for one family module."""

    def build(recipe, out_dir=None):
        out_dir = Path(out_dir)
        shape = recipe["sections"]["shape"]
        foliage, atlas = family.paint_foliage(shape)
        bark = family.paint_bark(shape) if family.SPEC.get("bark_px") else None
        plant = family.Plant(shape, int(recipe["seed"]), atlas)
        applied = None
        # Far levels first so the scene left behind (and any saved .blend) is the near level.
        for lod in reversed(range(family.SPEC["lods"])):
            _scene(recipe, family, plant, foliage, bark, lod)
            settings = export_glb(out_dir / f"lod{lod}.glb", EXPORT_OVERRIDES)
            if lod == 0:
                applied = settings
        return applied

    return build
