"""Stylized Realism capybara: sculpt in Blender, ship a baked runtime mesh (SR12).

The same pipeline as the light theropod (docs/sr/PIPELINE.md): anatomical
skeleton -> distance-field masses -> OpenVDB sculpt -> decimated runtime mesh
-> region-seamed UVs -> Cycles bakes of color, normal, roughness and
occlusion -> Game Rig with ownership skin weights and the clip library.
"""

from math import cos, sin, tau

import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.quadruped import body as body_parts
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
    return body_parts.region(influences, REGIONS, LIMBS)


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
    return body_parts.runtime(prims, "capybara_body", "Capybara runtime", RUNTIME_SOURCE_VOXEL, BODY_TRIANGLES)


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    prims = flesh.primitives(anatomy["ear_notch"])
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
    sculpt_teeth = body_parts.shell_object(shells, matrix, "sculpt_incisors")
    sculpt_teeth.data.materials.append(shading.incisor_material())
    body = body_parts.finish_runtime(body, matrix, body_parts.shell_object(shells, matrix, "incisors"))
    body.parent = root
    rigid = body_parts.rigid_assignment(body, shells, matrix)
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones().items()}
    reference = np.array([tuple(matrix.inverted() @ vertex.co) for vertex in body.data.vertices])
    corner, tip = (np.asarray(point) for point in MOUTH)

    def split(points, totals):
        skinning.mouth_split(points, totals, corner, tip, LIP, CHEEK)

    skin = skinning.skin(reference, prims, rest_bones(), split)
    for index, bone in rigid.items():
        skin[index] = [(bone, 1.0)]
    unwrapping.unwrap(body, skin, rigid, final_bones, _region, BILATERAL, LIMB_BONE)
    cage = body_parts.cage(body, rigid, {k: v for k, v in rest_bones().items() if k != "root"}, matrix, MOUTH[0])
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
