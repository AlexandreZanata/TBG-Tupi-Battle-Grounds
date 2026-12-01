"""Stylized Realism toxodon: sculpt in Blender, ship a baked runtime mesh (SR13).

The capybara's pipeline (docs/sr/PIPELINE.md) on the shared quadruped
blocks: anatomical skeleton -> distance-field masses -> OpenVDB sculpt ->
decimated runtime mesh -> region-seamed UVs -> Cycles bakes of color,
normal, roughness and occlusion -> Game Rig with ownership skin weights and
the clip library. The ancestral (mini-boss) form is a recipe variant: same
rig, topology and clips, a larger length, darker paint and scars.
"""

import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.quadruped import body as body_parts
from generators.sculpt import bake as baking, rigging, skinning, surface, unwrap as unwrapping

from . import flesh, motion, shading
from .flesh import MOUTH
from .skeleton import PARENTS, bones as rest_bones

SCULPT_VOXEL = 0.0035
RUNTIME_SOURCE_VOXEL = 0.0055
BODY_TRIANGLES = 6800
AO_SIZE = 512
LIP = 0.0060
CHEEK = 0.05
# The authoring model is half size; cage limits scale with it.
CAGE_LARGEST = 0.045
CAGE_LIP = (0.045, 0.032)
CAGE_MOUTH_EXTRUDE = 0.014
REGIONS = {
    "head": "head", "jaw": "head", "ear_l": "head", "ear_r": "head",
    "neck": "neck", "spine_02": "chest", "spine_01": "barrel", "pelvis": "rump",
    "tail_01": "tail", "tail_02": "tail",
}
BILATERAL = {"head", "muzzle", "neck", "chest", "barrel", "rump", "tail"}
# The blunt muzzle wraps almost all the way around the head joint; as part of
# the head island it unwrapped into a sliver and baked smeared and dark, so
# everything in front of this depth (authoring space) gets its own islands.
MUZZLE_Y = -0.70
LIMBS = (("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"),
         ("upperarm", "upperarm"), ("forearm", "forearm"), ("hand", "hand"), ("finger", "hand"))
LIMB_BONE = {"thigh": "thigh", "shin": "shin", "foot": "foot", "upperarm": "upperarm", "forearm": "forearm",
             "hand": "hand"}


def _region(influences):
    return body_parts.region(influences, REGIONS, LIMBS)


def _face_region(center, region, authoring):
    if region == "head" and (authoring @ center).y < MUZZLE_Y:
        return "muzzle"
    return region


def _landmarks(prims, matrix):
    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            outward = center + Vector((sign * prim.radii[0] * 0.8, -prim.radii[0] * 0.5, prim.radii[0] * 0.2))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    scale = matrix.to_scale().x
    tuft = next(prim for prim in prims if prim.tags.get("tuft"))
    return {
        "eyes": eyes,
        "eye_radius": next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * scale,
        "belly_z": (matrix @ Vector((0.0, 0.0, 0.40))).z,
        "face_y": (matrix @ Vector((0.0, -0.62, 0.0))).y,
        "neck_y": ((matrix @ Vector((0.0, -0.30, 0.0))).y, (matrix @ Vector((0.0, -0.53, 0.0))).y),
        "nose_y": (matrix @ Vector((0.0, -0.858, 0.0))).y,
        "mouth_z": (matrix @ Vector(MOUTH[1])).z,
        "hoof_z": (matrix @ Vector((0.0, 0.0, 0.040))).z,
        "tuft": tuple(matrix @ Vector(tuft.a)),
        "tuft_radius": tuft.radii[2] * scale,
    }


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    prims = flesh.primitives()

    # Ground at the shipped mesh's lowest point; scale so its snout-to-tail
    # length is the recipe's.
    body = body_parts.runtime(prims, "toxodon_body", "Toxodon runtime", RUNTIME_SOURCE_VOXEL, BODY_TRIANGLES)
    heights = [vertex.co.z for vertex in body.data.vertices]
    depths = [vertex.co.y for vertex in body.data.vertices]
    ground = min(heights)
    scale = anatomy["length_m"] / (max(depths) - min(depths))
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))
    landmarks = _landmarks(prims, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = surface.link("sculpt", surface.field_mesh("Toxodon sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.modifiers.new("smooth sculpt", "SUBSURF").levels = 1
    sculpt.data.materials.append(shading.hide_material(appearance, landmarks, recipe["seed"]))
    body = body_parts.finish_runtime(body, matrix)
    body.parent = root
    final_bones = {name: (matrix @ head, matrix @ tail) for name, (head, tail) in rest_bones().items()}
    reference = np.array([tuple(matrix.inverted() @ vertex.co) for vertex in body.data.vertices])
    corner, tip = (np.asarray(point) for point in MOUTH)

    def split(points, totals):
        skinning.mouth_split(points, totals, corner, tip, LIP, CHEEK)

    skin = skinning.skin(reference, prims, rest_bones(), split)
    authoring = matrix.inverted()
    unwrapping.unwrap(body, skin, {}, final_bones, _region, BILATERAL, LIMB_BONE,
                      lambda center, _normal, region: _face_region(center, region, authoring))
    cage = body_parts.cage(body, (), {k: v for k, v in rest_bones().items() if k != "root"}, matrix, MOUTH[0],
                           CAGE_LARGEST, CAGE_LIP, mouth_tip=MOUTH[1], mouth_extrude=CAGE_MOUTH_EXTRUDE)
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    body.active_material.name = "Toxodon hide"
    baking.bake_maps(body, [sculpt], cage, maps, ao_distance=0.15 * scale * 1.6, ao_size=AO_SIZE)
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rigging.create(root, final_bones, PARENTS, "Toxodon")
    rigging.bind(body, armature, skin, PARENTS, "Toxodon")
    motion.bake(armature, final_bones, scale)
