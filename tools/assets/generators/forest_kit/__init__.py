"""Ancestral Forest kit: static environment models through the sculpt-and-bake path.

Trees, rocks, logs and shrubs are distance-field sculpts decimated to their
runtime budget and baked to small textures. Ferns and grass are explicit
blades colored per vertex, with no textures. All are closed shells with one
material, so the renderer can batch every instance of a model (SR05, ART-010).
"""

from math import radians

import bmesh
import bpy
import numpy as np

from generators.sculpt import bake, sdf, surface

from . import materials, shapes

# Runtime triangle targets per kind, at or below the SR proposal ceilings.
SCULPTED = {
    "tree": (shapes.tree, materials.tree, 0.05, 1950, 512),
    "rock": (shapes.rock, materials.rock, 0.02, 280, 256),
    "log": (shapes.log, materials.log, 0.015, 290, 256),
    "shrub": (shapes.shrub, materials.shrub, 0.02, 280, 256),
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


def _leaf_mask(sculpt, prims):
    """Per-vertex leaf ownership, read by the sculpt material as `leaf_mask`."""
    leaves = [prim for prim in prims if prim.tags.get("leaves")]
    bark = [prim for prim in prims if prim.tags.get("bark")]
    if not leaves or not bark:
        return
    points = np.array([tuple(vertex.co) for vertex in sculpt.data.vertices])
    near_leaf = np.min([sdf.distance(prim, points) for prim in leaves], axis=0)
    near_bark = np.min([sdf.distance(prim, points) for prim in bark], axis=0)
    mask = np.clip(0.5 + (near_bark - near_leaf) / 0.3, 0.0, 1.0)
    attribute = sculpt.data.attributes.new("leaf_mask", "FLOAT", "POINT")
    attribute.data.foreach_set("value", mask.astype(np.float32))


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
    _leaf_mask(sculpt, prims)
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


def _blade_mesh(blades, base_color, tip_color):
    vertices, faces, colors = [], [], []
    for rings, tip in blades:
        start = len(vertices)
        sides = len(rings[0])
        for row, ring in enumerate(rings):
            vertices.extend(tuple(point) for point in ring)
            colors.extend([row / len(rings)] * sides)
        vertices.append(tuple(tip))
        colors.append(1.0)
        faces.append(tuple(start + index for index in reversed(range(sides))))
        for row in range(len(rings) - 1):
            for index in range(sides):
                following = (index + 1) % sides
                faces.append((start + row * sides + index, start + row * sides + following,
                              start + (row + 1) * sides + following, start + (row + 1) * sides + index))
        last = start + (len(rings) - 1) * sides
        for index in range(sides):
            faces.append((last + index, last + (index + 1) % sides, len(vertices) - 1))
    mesh = bpy.data.meshes.new("blades")
    mesh.from_pydata(vertices, [], faces)
    attribute = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for index, fraction in enumerate(colors):
        attribute.data[index].color = tuple(a + (b - a) * fraction for a, b in zip(base_color, tip_color))
    return mesh


def build_blades(kind, recipe):
    params = recipe["sections"]["shape"]
    blades = (shapes.fern if kind == "fern" else shapes.grass)(params, recipe["seed"])
    base, tip = bake.color(params, "base"), bake.color(params, "tip")
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    body = surface.link(kind, _blade_mesh(blades, base, tip))
    _triangulate(body)
    _smart_uv(body)
    material = bpy.data.materials.new(f"Forest kit {kind}")
    material.use_nodes = True
    material.use_backface_culling = True
    n = bake.Nodes(material)
    attribute = n.new("ShaderNodeVertexColor")
    attribute.layer_name = "Col"
    shader = n.nodes["Principled BSDF"]
    n.link(attribute.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.8
    shader.inputs["Metallic"].default_value = 0.0
    body.data.materials.append(material)
    body.parent = root


def builder(kind):
    if kind in SCULPTED:
        return lambda recipe: build_sculpted(kind, recipe)
    return lambda recipe: build_blades(kind, recipe)
