"""Paint the shared atlas once, then mesh, dress and export every LOD of one arena design."""

from math import radians
from pathlib import Path

import bmesh
import bpy
import numpy as np

from exporters.gltf import export_glb
from generators.sculpt import bake

from . import atlas
from .catalog import DESIGNS, SPEC
from .models import MODELS

EXPORT_OVERRIDES = {"export_tangents": True}
SHARP_DEG = 44.0


def _srgb(array):
    return np.where(array <= 0.0031308, array * 12.92, 1.055 * np.power(np.clip(array, 0, 1), 1 / 2.4) - 0.055)


def _rgba(array):
    out = np.ones((*array.shape[:2], 4))
    out[..., :3] = array[..., :3]
    return out


def material(maps, size, glowing, label="Ancestral Arena | stone, bone and fire trims", prefix="arena"):
    """Shared kit material at one atlas size; the emission map only ships where fire is used."""
    color, normal, orm, glow = maps
    edge = max(64, size)
    images = {
        "color": (_srgb(atlas.downsize(color, edge)), "sRGB", edge),
        "normal": (atlas.downsize(normal, edge), "Non-Color", edge),
        "orm": (atlas.downsize(orm, edge // 2), "Non-Color", edge // 2),
    }
    if glowing:
        images["glow"] = (_srgb(atlas.downsize(glow, edge // 2)), "sRGB", edge // 2)
    stored = {}
    for role, (array, space, px) in images.items():
        image = bake.new_image(f"{prefix}_{role}", px, space)
        bake.store(image, _rgba(array))
        stored[role] = image
    mat = bake.runtime_material(stored)
    mat.name = f"{label} {edge}"
    if glowing:
        tree = mat.node_tree
        emitter = tree.nodes.new("ShaderNodeTexImage")
        emitter.image = stored["glow"]
        shader = tree.nodes["Principled BSDF"]
        shader.inputs["Emission Strength"].default_value = 1.0
        tree.links.new(emitter.outputs["Color"], shader.inputs["Emission Color"])
    bake.pack(stored)
    return mat


def scene(mason, name, maps, tex, glowing_regions, label, prefix):
    """Finish a Mason into the single `asset_root` mesh with the shared kit material."""
    data = mason.finish()
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(SHARP_DEG)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new(name)
    data.to_mesh(mesh)
    data.free()
    for poly in mesh.polygons:
        poly.use_smooth = True
    glowing = bool(mason.used & set(glowing_regions))
    mesh.materials.append(material(maps, tex, glowing, label, prefix))
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root


def build_kit(recipe, out_dir, designs, spec, models, maps, glowing_regions, label, prefix, **options):
    """Export lod0..lodN of one design; `options` reach the model callables (e.g. faction)."""
    out_dir = Path(out_dir)
    design = designs[int(recipe["sections"]["shape"]["design"])]
    levels, tex = spec[design]
    applied = None
    # Far levels first so the scene left behind is the near level.
    for lod in reversed(range(levels)):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        mason = models[design](lod, **options) if options else models[design](lod)
        scene(mason, f"{prefix}_{design}", maps, tex >> lod, glowing_regions, label, prefix)
        settings = export_glb(out_dir / f"lod{lod}.glb", EXPORT_OVERRIDES)
        if lod == 0:
            applied = settings
    return applied


def build(recipe, out_dir=None):
    return build_kit(recipe, out_dir, DESIGNS, SPEC, MODELS, atlas.paint(), atlas.GLOWING,
                     "Ancestral Arena | stone, bone and fire trims", "arena")
