"""Stylized Realism capybara: sculpt in Blender, ship a baked runtime mesh (SR12).

The same pipeline as the light theropod (docs/sr/PIPELINE.md): anatomical
skeleton -> distance-field masses -> OpenVDB sculpt -> decimated runtime mesh
-> region-seamed UVs -> Cycles bakes of color, normal, roughness and
occlusion -> Game Rig with ownership skin weights and the clip library.
"""

from math import cos, sin, tau

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.sculpt import bake as baking, rigging, skinning, surface, unwrap as unwrapping
from generators.theropod_sr.keratin import Shells

from . import flesh, motion, shading
from .flesh import MOUTH
from .skeleton import PARENTS, bones as rest_bones

SCULPT_VOXEL = 0.0035
RUNTIME_SOURCE_VOXEL = 0.006
BODY_TRIANGLES = 7400
AO_SIZE = 512
LIP = 0.0040
CHEEK = 0.05
REGIONS = {
    "head": "head", "jaw": "head", "ear_l": "head", "ear_r": "head",
    "neck": "neck", "spine_02": "chest", "spine_01": "barrel", "pelvis": "rump",
}
BILATERAL = {"head", "neck", "chest", "barrel", "rump"}
LIMBS = (("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"),
         ("upperarm", "upperarm"), ("forearm", "forearm"), ("hand", "hand"), ("finger", "hand"))
LIMB_BONE = {"thigh": "thigh", "shin": "shin", "foot": "foot", "upperarm": "upperarm", "forearm": "forearm",
             "hand": "hand"}


def _region(influences):
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in REGIONS:
        return REGIONS[bone]
    for prefix, name in LIMBS:
        if bone.startswith(prefix + "_"):
            return f"{name}_{bone[-1]}"
    return "barrel"


def _incisors():
    """Two upper and two lower chisel incisors, rigid to the head and the jaw."""
    shells = Shells()
    for bone, y, top, bottom in (("head", -0.741, 0.414, 0.384), ("jaw", -0.722, 0.372, 0.396)):
        for sign in (1, -1):
            x = sign * 0.0085
            ring = [Vector((x + 0.0065 * cos(a), y + 0.0045 * sin(a), top))
                    for a in (tau * (index + 0.5) / 4 for index in range(4))]
            if bottom < top:
                ring.reverse()
            tip = Vector((x, y - 0.002, bottom))
            shells.add([ring], tip, bone, "tooth")
    return shells


def _shell_object(shells, matrix, name):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(shells.vertices, [], shells.faces)
    mesh.transform(matrix)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return surface.link(name, mesh)


def _landmarks(prims, matrix):
    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            outward = center + Vector((sign * prim.radii[0] * 0.8, -prim.radii[0] * 0.5, prim.radii[0] * 0.2))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    scale = matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * scale,
        "belly_z": (matrix @ Vector((0.0, 0.0, 0.215))).z,
        "face_y": (matrix @ Vector((0.0, -0.60, 0.0))).y,
        "nose_y": (matrix @ Vector((0.0, -0.762, 0.0))).y,
        "mouth_z": (matrix @ Vector(MOUTH[1])).z,
        "nostril_z": (matrix @ Vector((0.0, 0.0, 0.505))).z,
    }


def _runtime(prims):
    """The decimated runtime surface in authoring space; grounding is measured on it."""
    body = surface.link("capybara_body", surface.field_mesh("Capybara runtime", prims, RUNTIME_SOURCE_VOXEL))
    surface.decimate(body, BODY_TRIANGLES)
    return body


def _finish_runtime(body, matrix, shells_object):
    body.data.transform(matrix)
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


def _rigid_assignment(body, shells, matrix):
    """Incisor vertices keep their joint; match them by exact position."""
    lookup = {tuple(round(value, 5) for value in matrix @ Vector(point)): bone
              for point, bone in zip(shells.vertices, shells.bones)}
    result = {}
    for vertex in body.data.vertices:
        bone = lookup.get(tuple(round(value, 5) for value in vertex.co))
        if bone:
            result[vertex.index] = bone
    return result


def _cage(body, rigid, bones, matrix):
    """Inflate by about half the local limb radius; teeth and the lip line barely move."""
    corner = matrix @ Vector(MOUTH[0])
    segments = [(matrix @ head, matrix @ tail) for head, tail in bones.values()]
    heads = np.array([tuple(head) for head, _ in segments])
    tails = np.array([tuple(tail) for _, tail in segments])
    axis = tails - heads
    lengths = np.maximum((axis ** 2).sum(axis=1), 1e-12)

    def extrude(_, point):
        if abs(point.y - corner.y) < 0.04 and abs(point.z - corner.z) < 0.03:
            return 0.003
        offset = np.array(tuple(point)) - heads
        t = np.clip((offset * axis).sum(axis=1) / lengths, 0.0, 1.0)
        nearest = np.linalg.norm(offset - t[:, None] * axis, axis=1).min()
        return float(np.clip(0.5 * nearest, 0.003, 0.02))

    return baking.uniform_cage(body, extrude, rigid=rigid)


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    prims = flesh.primitives()
    shells = _incisors()

    # Ground at the shipped mesh's lowest point (decimation may move vertices);
    # scale so its snout-to-rump length is the recipe's.
    body = _runtime(prims)
    heights = [vertex.co.z for vertex in body.data.vertices]
    depths = [vertex.co.y for vertex in body.data.vertices]
    ground = min(heights)
    scale = anatomy["length_m"] / (max(depths) - min(depths))
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))
    landmarks = _landmarks(prims, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = surface.link("sculpt", surface.field_mesh("Capybara sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.modifiers.new("smooth sculpt", "SUBSURF").levels = 1
    sculpt.data.materials.append(shading.coat_material(appearance, landmarks, recipe["seed"]))
    sculpt_teeth = _shell_object(shells, matrix, "sculpt_incisors")
    sculpt_teeth.data.materials.append(shading.incisor_material())
    body = _finish_runtime(body, matrix, _shell_object(shells, matrix, "incisors"))
    body.parent = root
    rigid = _rigid_assignment(body, shells, matrix)
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones().items()}
    reference = np.array([tuple(matrix.inverted() @ vertex.co) for vertex in body.data.vertices])
    corner, tip = (np.asarray(point) for point in MOUTH)

    def split(points, totals):
        skinning.mouth_split(points, totals, corner, tip, LIP, CHEEK)

    skin = skinning.skin(reference, prims, rest_bones(), split)
    for index, bone in rigid.items():
        skin[index] = [(bone, 1.0)]
    unwrapping.unwrap(body, skin, rigid, final_bones, _region, BILATERAL, LIMB_BONE)
    cage = _cage(body, rigid, {k: v for k, v in rest_bones().items() if k != "root"}, matrix)
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    body.active_material.name = "Capybara coat"
    baking.bake_maps(body, [sculpt, sculpt_teeth], cage, maps, ao_distance=0.15 * scale * 1.6, ao_size=AO_SIZE)
    for obj in (sculpt, sculpt_teeth, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rigging.create(root, final_bones, PARENTS, "Capybara")
    rigging.bind(body, armature, skin, PARENTS, "Capybara")
    motion.bake(armature, final_bones, scale)
