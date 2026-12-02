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
    "tree": (shapes.tree, materials.tree, 0.05, 2200, 512),
    "rock": (shapes.rock, materials.rock, 0.018, 480, 512),
    "log": (shapes.log, materials.log, 0.015, 360, 512),
    "shrub": (shapes.shrub, materials.shrub, 0.02, 340, 512),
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


def _append_blades(vertices, faces, colors, blades, base_color, tip_color):
    for rings, tip in blades:
        start = len(vertices)
        sides = len(rings[0])
        for row, ring in enumerate(rings):
            fraction = row / len(rings)
            col = tuple(a + (b - a) * fraction for a, b in zip(base_color, tip_color))
            vertices.extend(tuple(point) for point in ring)
            colors.extend([col] * sides)
        vertices.append(tuple(tip))
        colors.append(tip_color)
        faces.append(tuple(start + index for index in reversed(range(sides))))
        for row in range(len(rings) - 1):
            for index in range(sides):
                following = (index + 1) % sides
                faces.append((start + row * sides + index, start + row * sides + following,
                              start + (row + 1) * sides + following, start + (row + 1) * sides + index))
        last = start + (len(rings) - 1) * sides
        for index in range(sides):
            faces.append((last + index, last + (index + 1) % sides, len(vertices) - 1))


def _append_octahedron(vertices, faces, colors, center, radius, col_top, col_base):
    cx, cy, cz = center
    start = len(vertices)
    pts = [
        (cx, cy, cz + radius * 0.55),
        (cx + radius, cy, cz),
        (cx, cy + radius, cz),
        (cx - radius, cy, cz),
        (cx, cy - radius, cz),
        (cx, cy, cz - radius * 0.45),
    ]
    vertices.extend(pts)
    colors.extend([col_top, col_top, col_top, col_top, col_top, col_base])
    for i in range(4):
        j = (i + 1) % 4
        faces.append((start, start + 1 + i, start + 1 + j))
        faces.append((start + 5, start + 1 + j, start + 1 + i))


def _append_capsule(vertices, faces, colors, top, direction, radius, length, col):
    from math import cos, sin, tau
    from mathutils import Vector
    axis = Vector(direction).normalized()
    side = axis.orthogonal().normalized()
    other = axis.cross(side).normalized()
    top_v = Vector(top)
    bot_v = top_v - axis * length
    sides = 6
    rings = [
        (bot_v - axis * radius * 0.4, radius * 0.45),
        (bot_v + axis * length * 0.15, radius),
        (top_v - axis * length * 0.15, radius),
        (top_v + axis * radius * 0.35, radius * 0.45),
    ]
    start = len(vertices)
    for center, rad in rings:
        for k in range(sides):
            ang = tau * k / sides
            p = center + side * cos(ang) * rad + other * sin(ang) * rad
            vertices.append(tuple(p))
            colors.append(col)
    faces.append(tuple(start + k for k in reversed(range(sides))))
    for row in range(len(rings) - 1):
        for k in range(sides):
            nk = (k + 1) % sides
            faces.append((start + row * sides + k, start + row * sides + nk,
                          start + (row + 1) * sides + nk, start + (row + 1) * sides + k))
    last = start + (len(rings) - 1) * sides
    faces.append(tuple(last + k for k in range(sides)))


def _append_lilypad(vertices, faces, colors, ox, oy, radius, rot, inner_col, outer_col):
    """Closed flat notched lily pad disc with soft bevel thickness."""
    from math import cos, sin, tau
    steps = 12
    # Leave a small 28-degree radial V-notch like a real water lily leaf.
    notch = 0.48
    half_h = 0.008
    start = len(vertices)
    # Center top (0) and center bottom (1), pulled slightly toward notch mouth.
    vertices.append((ox, oy, half_h))
    colors.append(inner_col)
    vertices.append((ox, oy, -half_h))
    colors.append(inner_col)
    rim_top = []
    rim_bot = []
    for i in range(steps):
        frac = i / (steps - 1)
        ang = rot + notch * 0.5 + (tau - notch) * frac
        r = radius * (0.94 + 0.06 * sin(frac * tau * 2.0))
        x, y = ox + cos(ang) * r, oy + sin(ang) * r
        rim_top.append(len(vertices))
        vertices.append((x, y, half_h))
        colors.append(outer_col)
        rim_bot.append(len(vertices))
        vertices.append((x, y, -half_h))
        colors.append(inner_col)
    # Top and bottom fans.
    for i in range(steps - 1):
        faces.append((start, rim_top[i], rim_top[i + 1]))
        faces.append((start + 1, rim_bot[i + 1], rim_bot[i]))
        faces.append((rim_top[i], rim_bot[i], rim_bot[i + 1], rim_top[i + 1]))
    # Close both radial walls of the V-notch so the shell is strictly closed two-manifold.
    faces.append((start, start + 1, rim_bot[0], rim_top[0]))
    faces.append((start, rim_top[-1], rim_bot[-1], start + 1))


def _vertex_colored_mesh(vertices, faces, colors):
    mesh = bpy.data.meshes.new("foliage")
    mesh.from_pydata(vertices, [], faces)
    attribute = mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for index, col in enumerate(colors):
        attribute.data[index].color = col
    return mesh


def build_blades(kind, recipe):
    params = recipe["sections"]["shape"]
    vertices, faces, colors = [], [], []
    roughness = 0.78
    if kind in ("fern", "grass"):
        blades = (shapes.fern if kind == "fern" else shapes.grass)(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"))
    elif kind == "flower":
        blades, blossoms = shapes.flower(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"))
        white = bake.color(params, "petal_a")
        gold = bake.color(params, "petal_b")
        base_col = bake.color(params, "tip")
        for center, rad, is_a in blossoms:
            _append_octahedron(vertices, faces, colors, center, rad, white if is_a else gold, base_col)
        roughness = 0.72
    elif kind == "reed":
        blades, cattails = shapes.reed(params, recipe["seed"])
        _append_blades(vertices, faces, colors, blades, bake.color(params, "base"), bake.color(params, "tip"))
        head_col = bake.color(params, "head")
        for top, direction, rad, length in cattails:
            _append_capsule(vertices, faces, colors, top, direction, rad, length, head_col)
        roughness = 0.80
    elif kind == "lilypad":
        pads = shapes.lilypad(params, recipe["seed"])
        inner = bake.color(params, "inner")
        outer = bake.color(params, "outer")
        for ox, oy, rad, rot in pads:
            _append_lilypad(vertices, faces, colors, ox, oy, rad, rot, inner, outer)
        roughness = 0.42
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    body = surface.link(kind, _vertex_colored_mesh(vertices, faces, colors))
    _triangulate(body)
    _check_closed(body, kind)
    _smart_uv(body)
    material = bpy.data.materials.new(f"Forest kit {kind}")
    material.use_nodes = True
    material.use_backface_culling = True
    n = bake.Nodes(material)
    attribute = n.new("ShaderNodeVertexColor")
    attribute.layer_name = "Col"
    shader = n.nodes["Principled BSDF"]
    n.link(attribute.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = 0.0
    body.data.materials.append(material)
    body.parent = root


def builder(kind):
    if kind == "tree":
        from . import broadleaf
        return broadleaf.build
    if kind in SCULPTED:
        return lambda recipe: build_sculpted(kind, recipe)
    return lambda recipe: build_blades(kind, recipe)
