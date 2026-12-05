"""The canonical's LOD 1: the survivor distant tier (humanoid/lod.py) for the `body` mesh with both UV maps."""

import bmesh
import bpy

from generators.humanoid.lod import DISTANT_TRIANGLES
from generators.humanoid.survivor.cleanup import clean_distant, omit_nails


def distant(high, low, export):
    """Import LOD 0, drop expressions and nails, reduce to the distant budget and export LOD 1."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=str(high), merge_vertices=True)
    body = next(obj for obj in bpy.data.objects if obj.type == "MESH" and obj.vertex_groups)
    body.shape_key_clear()
    bm = bmesh.new()
    bm.from_mesh(body.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0000005)
    omit_nails(bm)
    bm.to_mesh(body.data)
    bm.free()
    bpy.context.view_layer.objects.active = body
    modifier = body.modifiers.new("Distant mesh", "DECIMATE")
    triangles = sum(len(polygon.vertices) - 2 for polygon in body.data.polygons)
    modifier.ratio = min(0.42, DISTANT_TRIANGLES / max(triangles, 1))
    modifier.use_collapse_triangulate = True
    bpy.ops.object.modifier_move_to_index(modifier=modifier.name, index=0)
    bpy.ops.object.modifier_apply(modifier=modifier.name)
    clean_distant(body.data)
    # Quadric collapse can extrapolate UVs a hair past their island border.
    for layer in body.data.uv_layers:
        for loop in layer.data:
            loop.uv = tuple(min(1.0, max(0.0, value)) for value in loop.uv)
    bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    body.name = body.data.name = "body"
    for image in bpy.data.images:
        if image.type == "IMAGE" and min(image.size) > 256:
            factor = min(image.size) // 256
            image.scale(image.size[0] // factor, image.size[1] // factor)
            image.pack()
    return export(low)
