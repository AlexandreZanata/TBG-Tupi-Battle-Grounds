"""Modular equipment (AF07, ART-008): rigid items attached at a wearer's socket."""

from math import radians

import bmesh
import bpy

from generators.sculpt import bake as baking

from . import saddle, texture

SHARP_DEG = 40.0


def build_saddle(recipe):
    """The raptor saddle: one rigid mesh, one material, origin at `socket_saddle`."""
    appearance = recipe["sections"]["appearance"]
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    data = saddle.mesh()
    # Crisp rims on the slabs and straps; smooth curvature elsewhere.
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(SHARP_DEG)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new("Raptor saddle")
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    obj = bpy.data.objects.new("raptor_saddle", mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root
    color, normal, orm = texture.paint(appearance, recipe["seed"])
    maps = {"color": baking.new_image("color", texture.SIZE, "sRGB"),
            "normal": baking.new_image("normal", texture.SIZE, "Non-Color"),
            "orm": baking.new_image("orm", texture.SIZE // 2, "Non-Color")}
    for name, array in (("color", color), ("normal", normal), ("orm", orm)):
        baking.store(maps[name], array)
    material = baking.runtime_material(maps)
    material.name = "Raptor saddle"
    mesh.materials.append(material)
    baking.pack(maps)
