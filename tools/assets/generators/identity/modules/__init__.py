"""Hair and beard modules of the Living Identity family (ART-016): one skinned file per style.

Each module is fitted to the published canonical (`context.Canonical`) at both LODs and exported with a
small `humanoid_v2` armature (`identity_family.MODULE_PARENTS`) that the client replaces by the look's own
joints. Anchors are not written here: the canonical's build reads the published module files and records
one canonical vertex per module vertex in `identity.bin`.
"""

from pathlib import Path

import bpy
import numpy as np

from exporters.gltf import export_glb
from generators import identity_family
from generators.sculpt import rigging

from . import beard, context, hair_styles, texture
from .mesh import FUR, WHITE
from ..body_targets import Matches
from ..head_model import HeadModel

BUDGETS = {"hair": (identity_family.HAIR_TRIANGLES, identity_family.MODULE_LOD1_TRIANGLES),
           "beard": (identity_family.BEARD_TRIANGLES, identity_family.MODULE_LOD1_TRIANGLES)}
# COLOR_0 carries the fur layers' shade and density (glTF multiplies it into the base colour).
EXPORT = {"export_animations": False, "export_vertex_color": "ACTIVE"}


def style_of(recipe):
    """(kind, style id) of a module recipe."""
    module = recipe["sections"]["module"]
    kind = "hair" if int(module["kind"]) == 0 else "beard"
    styles = identity_family.hair_styles() if kind == "hair" else identity_family.beard_styles()
    return kind, styles[int(module["style"])]


def fit(kind, style, level):
    """The module mesh of one LOD, fitted to the canonical of the same LOD."""
    ctx = context.Canonical(level)
    if kind == "hair":
        return hair_styles.build(ctx, style, level), ctx
    model = HeadModel() if level == 0 else None
    matches = Matches(ctx.lod, model) if level == 0 else None
    return beard.build(ctx, style, level, matches, model), ctx


def stage(m, ctx, name, seed):
    """A fresh scene with `asset_root`, the module rig and the skinned module mesh."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 30
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    bones = {name: ctx.bones[name] for name in identity_family.MODULE_PARENTS}
    armature = rigging.create(root, bones, identity_family.MODULE_PARENTS, "Identity module")
    points, faces, uvs, skins = m.arrays()
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata((points - np.array((0.0, 0.0, ctx.ground))).tolist(), [], faces)
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", np.array([c for face in uvs for c in face]).ravel())
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    mesh.materials.append(texture.material(seed))
    if FUR in m.material:
        mesh.materials.append(texture.fur_material(seed))
        mesh.polygons.foreach_set("material_index", np.array(m.material, dtype=np.int32))
    if any(color != WHITE for color in m.color):
        colors = mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
        colors.data.foreach_set("color", np.array(m.color, dtype=np.float32).ravel())
        mesh.color_attributes.active_color = colors
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    rigging.bind(obj, armature, skins, identity_family.MODULE_PARENTS, "Identity module")
    return obj


def build(recipe, out_dir):
    out_dir = Path(out_dir)
    kind, style = style_of(recipe)
    applied = None
    for level in (0, 1):
        m, ctx = fit(kind, style, level)
        if m.triangles() > BUDGETS[kind][level]:
            raise ValueError(f"{kind}.{style} LOD {level} has {m.triangles()} triangles (budget {BUDGETS[kind][level]})")
        stage(m, ctx, f"{kind}_{style}", recipe["seed"])
        applied = export_glb(out_dir / f"lod{level}.glb", EXPORT)
    return applied
