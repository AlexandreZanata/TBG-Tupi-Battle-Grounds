"""Ancestral Forest kit: skeleton-grown vegetation with ENV03 wind metadata and sculpted geology.

Trees, the shrub, Cecropia, Parana pine and the tree fern (`tree_grower` species modules)
and the ground cover (`groundcover`) export their own LOD chains with woody/canopy
primitives, the `wind` UV and material extras (ENV03, ENV07, ENV09). Rocks and fallen logs
are high-resolution sculpts baked to 1024 px PBR maps; the log also exports decimated LODs.
Every shell is a strictly closed outward-wound two-manifold (`ART-003-I01`, `ART-009-I03`,
`ART-010`).
"""

from math import radians

import bmesh
import bpy

from generators.sculpt import bake, surface

from . import materials, shapes

# Runtime triangle & texture targets per sculpted geology/log kind (within 4x ART-010 budgets).
SCULPTED = {
    "rock": (shapes.rock, materials.rock, 0.013, 1600, 1024),
    "log": (shapes.log, materials.log, 0.012, 1400, 1024),
}


def _smart_uv(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=radians(60), island_margin=0.0, area_weight=0.0,
                             correct_aspect=True, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.01, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def _triangulate(obj):
    data = bmesh.new()
    data.from_mesh(obj.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(obj.data)
    data.free()
    for polygon in obj.data.polygons:
        polygon.use_smooth = True


def _check_closed(obj, kind):
    data = bmesh.new()
    data.from_mesh(obj.data)
    open_edges = sum(1 for edge in data.edges if not edge.is_manifold)
    data.free()
    if open_edges:
        raise ValueError(f"the {kind} runtime mesh has {open_edges} non-manifold edges; thicken thin parts")


def build_sculpted(kind, recipe):
    shape, material, voxel, triangles, size = SCULPTED[kind]
    params = recipe["sections"]["shape"]
    prims, landmarks = shape(params, recipe["seed"])
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = surface.link("sculpt", surface.field_mesh(f"{kind} sculpt", prims, voxel))
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.data.materials.append(material(params, landmarks))
    body = surface.link(kind, surface.field_mesh(f"{kind} runtime", prims, voxel * 1.25))
    surface.decimate(body, triangles)
    _triangulate(body)
    _check_closed(body, kind)
    _smart_uv(body)
    cage = bake.uniform_cage(body, 0.25 * voxel * 4)
    images = bake.images(size)
    body.data.materials.append(bake.runtime_material(images))
    bake.bake_maps(body, [sculpt], cage, images, ao_distance=0.6 * (prims[0].r1 if prims[0].kind == "cone" else 0.5))
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)
    body.parent = root


LOG_LODS = (None, 0.40, 0.375)   # lod1 keeps 40 % of lod0, lod2 37.5 % of lod1 (15 % of lod0)


def build_log(recipe, out_dir):
    """Sculpted fallen log plus decimated lod1/lod2; rigid ENV03 metadata (wind UV all zero)."""
    from exporters.gltf import export_glb

    from . import vegetation as veg
    build_sculpted("log", recipe)
    body = next(obj for obj in bpy.data.objects if obj.type == "MESH")
    body.data.materials[0].name = f"{recipe['id']} Bark"
    veg.tag(body.data.materials[0], "main_trunk", "rigid")
    wind = body.data.uv_layers.new(name="wind")
    for item in wind.data:
        item.uv = (0.0, 1.0)   # the glTF exporter stores 1 - v, so TEXCOORD_1 is (0, 0)
    body.data.uv_layers.active = body.data.uv_layers[0]
    body.data.uv_layers[0].active_render = True
    applied = None
    for lod, ratio in enumerate(LOG_LODS):
        if ratio:
            bpy.context.view_layer.objects.active = body
            modifier = body.modifiers.new("lod", "DECIMATE")
            modifier.ratio = ratio
            modifier.use_collapse_triangulate = True
            bpy.ops.object.modifier_apply(modifier=modifier.name)
            _check_closed(body, "log")
        settings = export_glb(out_dir / f"lod{lod}.glb", veg.EXPORT)
        applied = applied or settings
    return applied


def _lod_builders():
    from . import broadleaf, crowns, groundcover, understory
    return {
        "env_tree_v1": broadleaf.build,
        "env_cecropia_v1": crowns.build_cecropia,
        "env_parana_pine_v1": crowns.build_parana_pine,
        "env_tree_fern_v1": crowns.build_tree_fern,
        "env_shrub_v1": understory.build,
        "env_fern_v1": groundcover.build_fern,
        "env_grass_v1": groundcover.build_grass,
        "env_flower_v1": groundcover.build_flower,
        "env_reed_v1": groundcover.build_reed,
        "env_lilypad_v1": groundcover.build_lilypad,
        "env_log_v1": build_log,
    }


# Vegetation templates that export their own lod0-lod2 chain with ENV03 metadata (ENV09).
LOD_BUILDERS = _lod_builders()


def builder(kind):
    return lambda recipe: build_sculpted(kind, recipe)
