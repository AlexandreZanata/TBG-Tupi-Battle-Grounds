"""Explorer Outpost modular environment kit (ADR-0029, ART-009, ART-010).

Builds closed-shell architectural meshes and props sharing one cohesive
semi-realistic frontier PBR trimsheet (`textures.paint`). Each asset exports as
a single static mesh primitive with MikkTSpace tangents and one opaque PBR
material so `StaticProps` batches every instance cleanly.
"""

from math import radians

import bmesh
import bpy

from generators.sculpt import bake as baking

from . import distance, lodge, props, stable, textures, vault

SHARP_DEG = 42.0

KINDS = {
    "outpost_vault": (vault.mesh, 1024, "outpost_vault", "Outpost Vault", "Vault Timber and Iron"),
    "outpost_lodge": (lodge.mesh, 2048, "outpost_lodge", "Explorer Lodge", "Explorer Outpost Lodge"),
    "outpost_stable": (stable.mesh, 2048, "outpost_stable", "Mount Stable", "Explorer Outpost Stable"),
    "outpost_fence": (props.fence_mesh, 1024, "outpost_fence", "Outpost Fence", "Explorer Outpost Wood"),
    "outpost_gate_post": (props.gate_post_mesh, 1024, "outpost_gate_post", "Outpost Gatepost", "Explorer Outpost Gate"),
    "outpost_crates": (props.crates_mesh, 1024, "outpost_crates", "Outpost Crates", "Explorer Outpost Supplies"),
    "outpost_signpost": (props.signpost_mesh, 1024, "outpost_signpost", "Outpost Signpost", "Explorer Outpost Sign"),
}


def _build(kind, recipe, lod=0):
    mesh_fn, tex_size, obj_name, mesh_name, mat_name = KINDS[kind]
    params = recipe["sections"]["shape"]
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)

    data = mesh_fn(recipe["seed"])
    if lod:
        distance.reduce_detail(data, lod)
        tex_size = (512, 256)[lod - 1]
    sharp = [edge for edge in data.edges if edge.is_manifold and edge.calc_face_angle(0.0) > radians(SHARP_DEG)]
    bmesh.ops.split_edges(data, edges=sharp)
    mesh = bpy.data.meshes.new(mesh_name)
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = True

    obj = bpy.data.objects.new(obj_name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = root

    color, normal, orm = textures.paint(
        params, recipe["seed"], size=tex_size,
        weathered=kind in ("outpost_stable", "outpost_lodge", "outpost_fence"),
    )
    maps = {
        "color": baking.new_image("color", color.shape[0], "sRGB"),
        "normal": baking.new_image("normal", normal.shape[0], "Non-Color"),
        "orm": baking.new_image("orm", orm.shape[0], "Non-Color"),
    }
    for name, array in (("color", color), ("normal", normal), ("orm", orm)):
        baking.store(maps[name], array)
    material = baking.runtime_material(maps)
    material.name = mat_name
    mesh.materials.append(material)
    baking.pack(maps)


def builder(kind):
    return lambda recipe: _build(kind, recipe)


def distant(recipe, lod):
    kind = recipe["template"].removeprefix("env_").removesuffix("_v1")
    return _build(kind, recipe, lod)
