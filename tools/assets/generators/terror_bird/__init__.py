"""Stylized Realism AAA South American Terror Bird (Phorusrhacos / Kelenken) builder."""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.sculpt import bake as baking, surface

from . import flesh, keratin, motion, rig, shading, uv, weights
from .flesh import MOUTH
from .skeleton import Warp, bones as rest_bones, landmarks as rest_landmarks

SCULPT_VOXEL = 0.0048
RUNTIME_SOURCE_VOXEL = 0.0078
BODY_TRIANGLES = 6400
SUBDIVIDE_SCULPT = 1
AO_SIZE = 512


def _transform(ground, scale):
    return Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))


def _shell_object(shells, matrix):
    mesh = bpy.data.meshes.new("Terror Bird talons")
    mesh.from_pydata(shells.vertices, [], shells.faces)
    mesh.transform(matrix)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return surface.link("keratin", mesh)


def _shading_landmarks(points, prims, warp, matrix):
    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            outward = center + Vector((sign * prim.radii[0] * 0.9, -0.005, 0.002))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    corner, tip = (matrix @ warp.point(point, "head") for point in MOUTH)
    beak_start = matrix @ warp.point((0.0, -0.665, 1.80), "head")
    knee = matrix @ points["knee_l"]
    eye_radius = next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": eye_radius,
        "mouth_z": (tip.z, corner.z),
        "mouth_corner_y": corner.y,
        "snout": tuple(matrix @ points["beak_tip"]),
        "beak_tip": tuple(matrix @ points["beak_tip"]),
        "beak_start_y": beak_start.y,
        "skull_base": tuple(matrix @ points["skull_base"]),
        "knee_z": knee.z,
    }


def _sculpt(prims, matrix, material):
    sculpt = surface.link("sculpt", surface.field_mesh("Terror Bird sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    if SUBDIVIDE_SCULPT:
        modifier = sculpt.modifiers.new("smooth sculpt", "SUBSURF")
        modifier.levels = modifier.render_levels = SUBDIVIDE_SCULPT
    sculpt.data.materials.append(material)
    return sculpt


def _runtime(prims, matrix, shells_object):
    body = surface.link("terror_bird_body", surface.field_mesh("Terror Bird runtime", prims, RUNTIME_SOURCE_VOXEL))
    body.data.transform(matrix)
    surface.decimate(body, BODY_TRIANGLES)
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    shells_object.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    data = bmesh.new()
    data.from_mesh(body.data)
    bmesh.ops.triangulate(data, faces=list(data.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(body.data)
    data.free()
    for polygon in body.data.polygons:
        polygon.use_smooth = True
    return body


def _keratin_assignment(body, shells, matrix):
    lookup = {}
    for point, bone in zip(shells.vertices, shells.bones):
        lookup[tuple(round(value, 5) for value in matrix @ Vector(point))] = bone
    result = {}
    for vertex in body.data.vertices:
        bone = lookup.get(tuple(round(value, 5) for value in vertex.co))
        if bone:
            result[vertex.index] = bone
    return result


def _cage(body, keratin_vertices, bones, warp, matrix):
    corner = matrix @ warp.point(MOUTH[0], "head")
    segments = [(matrix @ head, matrix @ tail) for head, tail in bones.values()]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)

    def extrude(_, point):
        if abs(point.y - corner.y) < 0.05 and abs(point.z - corner.z) < 0.05:
            return 0.004
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.55 * nearest, 0.004, 0.022))

    return baking.uniform_cage(body, extrude, rigid=keratin_vertices)


def _bake(body, sources, cage, scale):
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    return baking.bake_maps(body, sources, cage, maps, ao_distance=0.22 * scale, ao_size=AO_SIZE)


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    warp = Warp(anatomy)
    canonical = flesh.primitives(anatomy)
    detailed = flesh.primitives(anatomy, appearance["muscle_definition"])
    points = rest_landmarks(anatomy)
    shells = keratin.build(canonical, warp)

    probe = surface.field_mesh("probe", canonical, RUNTIME_SOURCE_VOXEL)
    heights = [vertex.co.z for vertex in probe.vertices] + [vertex[2] for vertex in shells.vertices]
    ground, top = min(heights), max(heights)
    bpy.data.meshes.remove(probe)
    scale = anatomy["height_m"] / (top - ground)
    matrix = _transform(ground, scale)
    landmarks = _shading_landmarks(points, canonical, warp, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = _sculpt(detailed, matrix, shading.skin_material(appearance, landmarks, recipe["seed"]))
    sculpt_keratin = _shell_object(shells, matrix)
    sculpt_keratin.data.materials.append(shading.keratin_material(appearance))

    body = _runtime(canonical, matrix, _shell_object(shells, matrix))
    body.parent = root
    keratin_vertices = _keratin_assignment(body, shells, matrix)
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones(anatomy).items()}
    inverse = matrix.inverted()
    reference = np.array([tuple(inverse @ vertex.co) for vertex in body.data.vertices])
    skin = weights.skin(reference, canonical, rest_bones(anatomy), warp)
    for index, bone in keratin_vertices.items():
        skin[index] = [(bone, 1.0)]
    uv.unwrap(body, skin, keratin_vertices, final_bones)
    cage = _cage(
        body,
        keratin_vertices,
        {k: v for k, v in rest_bones(anatomy).items() if k != "root"},
        warp,
        matrix,
    )
    _bake(body, [sculpt, sculpt_keratin], cage, scale)
    for obj in (sculpt, sculpt_keratin, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rig.create(root, final_bones)
    rig.bind(body, armature, skin)
    motion.bake(armature, final_bones, scale)
