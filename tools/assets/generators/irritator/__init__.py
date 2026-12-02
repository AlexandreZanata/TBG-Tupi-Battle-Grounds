"""Stylized Realism AAA Irritator challengeri: sculpt in Blender, ship baked GLB.

Pipeline:
1. Anatomical spinosaurid skeleton (`skeleton.py`) + signed-distance masses (`flesh.py`)
2. High-poly OpenVDB sculpt + rigid keratin fishing claws, toe claws & conical teeth (`keratin.py`)
3. Decimated runtime body (`~6500` tris) joined with keratin shells (`<= 8500` total)
4. Region-seamed UVs + Cycles bake of 1024 px color/normal and 512 px ORM (`shading.py`)
5. 28-bone Game Rig (`irritator_spinosaur_v1`) and 8 baked 30 Hz clips (`motion.py`)
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.sculpt import bake as baking, rigging, skinning, surface
from generators.theropod_sr.uv import unwrap as theropod_unwrap

from . import flesh, keratin, motion, shading
from .flesh import MOUTH
from .skeleton import Warp, bones as rest_bones, landmarks as rest_landmarks
from generators.irritator_family import PARENTS

SCULPT_VOXEL = 0.0062
RUNTIME_SOURCE_VOXEL = 0.0085
BODY_TRIANGLES = 5600
SUBDIVIDE_SCULPT = 1
AO_SIZE = 512
LIP = 0.0045
CHEEK = 0.08


def _transform(ground, scale):
    return Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))


def _shell_object(shells, matrix):
    mesh = bpy.data.meshes.new("Irritator keratin")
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
    eye_radius = next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": eye_radius,
        "mouth_z": (tip.z, corner.z),
        "mouth_corner_y": corner.y,
        "snout": tuple(matrix @ points["snout"]),
        "skull_base": tuple(matrix @ points["skull_base"]),
        "crest_z": (matrix @ warp.point((0.0, -1.14, 1.88), "head")).z,
        "sail_z_low": (matrix @ warp.point((0.0, 0.0, 1.38), "body")).z,
        "sail_z_high": (matrix @ warp.point((0.0, 0.0, 1.54), "body")).z,
        "shoulder_y": (matrix @ points["shoulder"]).y,
        "tail_end_y": (matrix @ points["tail_5"]).y,
        "wet_z_low": (matrix @ Vector((0.0, 0.0, 0.35))).z,
        "wet_z_high": (matrix @ Vector((0.0, 0.0, 1.05))).z,
    }


def _sculpt(prims, matrix, material):
    sculpt = surface.link("sculpt", surface.field_mesh("Irritator sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    if SUBDIVIDE_SCULPT:
        modifier = sculpt.modifiers.new("smooth sculpt", "SUBSURF")
        modifier.levels = modifier.render_levels = SUBDIVIDE_SCULPT
    sculpt.data.materials.append(material)
    return sculpt


def _runtime(prims, matrix, shells_object):
    body = surface.link("irritator_body", surface.field_mesh("Irritator runtime", prims, RUNTIME_SOURCE_VOXEL))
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
        if abs(point.y - corner.y) < 0.06 and abs(point.z - corner.z) < 0.06:
            return 0.004
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.55 * nearest, 0.004, 0.026))

    return baking.uniform_cage(body, extrude, rigid=keratin_vertices)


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
    tooth_z = min(landmarks["mouth_z"]) - 0.14
    sculpt_keratin.data.materials.append(shading.keratin_material(appearance, tooth_z))

    body = _runtime(canonical, matrix, _shell_object(shells, matrix))
    body.parent = root
    keratin_vertices = _keratin_assignment(body, shells, matrix)
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones(anatomy).items()}
    inverse = matrix.inverted()
    reference = np.array([tuple(inverse @ vertex.co) for vertex in body.data.vertices])
    corner, tip = (np.asarray(warp.point(point, "head")) for point in MOUTH)

    def split(pts, totals):
        skinning.mouth_split(pts, totals, corner, tip, LIP, CHEEK * warp.head)

    skin = skinning.skin(reference, canonical, rest_bones(anatomy), split)
    for index, bone in keratin_vertices.items():
        skin[index] = [(bone, 1.0)]
    theropod_unwrap(body, skin, keratin_vertices, final_bones)
    cage = _cage(
        body,
        keratin_vertices,
        {k: v for k, v in rest_bones(anatomy).items() if k != "root"},
        warp,
        matrix,
    )
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    body.active_material.name = "Irritator hide"
    baking.bake_maps(body, [sculpt, sculpt_keratin], cage, maps, ao_distance=0.24 * scale, ao_size=AO_SIZE)
    for obj in (sculpt, sculpt_keratin, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rigging.create(root, final_bones, PARENTS, "Irritator")
    rigging.bind(body, armature, skin, PARENTS, "Irritator")
    motion.bake(armature, final_bones, scale)
