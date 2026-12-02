"""Stylized Realism AAA Megatherium americanum: sculpt in Blender, ship baked GLB.

Pipeline:
1. Half-size anatomical giant ground sloth skeleton (`skeleton.py`) + shaggy SDF (`flesh.py`)
2. Rigid curved keratin shells for 12 colossal sickle claws (`claws.py`)
3. Decimated runtime body (`~6200` tris) joined with giant claws (`~7100` total <= 10,000)
4. Region-seamed UVs + Cycles bake of 1024 px color/normal and 512 px ORM (`shading.py`)
5. 28-bone Game Rig (`megatherium_sloth_v1`) and 8 baked 30 Hz clips including bipedal
   rearing `Windup` and double colossal claw slam `Attack` (`motion.py`)
"""

import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators.quadruped import body as body_parts
from generators.sculpt import bake as baking, rigging, skinning, surface, unwrap as unwrapping

from . import claws, flesh, motion, shading
from .flesh import MOUTH
from .skeleton import PARENTS, bones as rest_bones

SCULPT_VOXEL = 0.0048
RUNTIME_SOURCE_VOXEL = 0.0066
BODY_TRIANGLES = 5400
AO_SIZE = 512
LIP = 0.0060
CHEEK = 0.048
CAGE_LARGEST = 0.042
CAGE_LIP = (0.042, 0.030)
CAGE_MOUTH_EXTRUDE = 0.012
MUZZLE_Y = -0.74

REGIONS = {
    "head": "head",
    "jaw": "head",
    "ear_l": "head",
    "ear_r": "head",
    "neck": "neck",
    "spine_02": "chest",
    "spine_01": "barrel",
    "pelvis": "rump",
    "tail_01": "tail",
    "tail_02": "tail",
    "tail_03": "tail",
}
BILATERAL = {"head", "muzzle", "neck", "chest", "barrel", "rump", "tail"}
LIMBS = (
    ("thigh", "thigh"),
    ("shin", "shin"),
    ("foot", "foot"),
    ("toe", "foot"),
    ("upperarm", "upperarm"),
    ("forearm", "forearm"),
    ("hand", "hand"),
    ("finger", "hand"),
)
LIMB_BONE = {
    "thigh": "thigh",
    "shin": "shin",
    "foot": "foot",
    "upperarm": "upperarm",
    "forearm": "forearm",
    "hand": "hand",
}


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
            outward = center + Vector((sign * prim.radii[0] * 0.85, -prim.radii[0] * 0.50, prim.radii[0] * 0.20))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    scale = matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * scale,
        "belly_z": (matrix @ Vector((0.0, 0.0, 0.42))).z,
        "shoulder_z": (matrix @ Vector((0.0, -0.24, 0.80))).z,
        "mane_y": ((matrix @ Vector((0.0, 0.02, 0.0))).y, (matrix @ Vector((0.0, -0.56, 0.0))).y),
        "face_y": (matrix @ Vector((0.0, -0.66, 0.0))).y,
        "nose_y": (matrix @ Vector((0.0, -0.880, 0.0))).y,
        "mouth_z": (matrix @ Vector(MOUTH[1])).z,
        "paw_z": (matrix @ Vector((0.0, 0.0, 0.14))).z,
    }


def build(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    prims = flesh.primitives()
    shells = claws.build()

    body = body_parts.runtime(prims, "megatherium_body", "Megatherium runtime", RUNTIME_SOURCE_VOXEL, BODY_TRIANGLES)
    heights = [v.co.z for v in body.data.vertices] + [v[2] for v in shells.vertices]
    depths = [v.co.y for v in body.data.vertices] + [v[1] for v in shells.vertices]
    ground = min(heights)
    scale = anatomy["length_m"] / (max(depths) - min(depths))
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))
    landmarks = _landmarks(prims, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)

    sculpt = surface.link("sculpt", surface.field_mesh("Megatherium sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.modifiers.new("smooth sculpt", "SUBSURF").levels = 1
    sculpt.data.materials.append(shading.hide_material(appearance, landmarks, recipe["seed"]))

    sculpt_claws = body_parts.shell_object(shells, matrix, "Megatherium claws sculpt")
    sculpt_claws.data.materials.append(shading.claw_material(appearance))

    runtime_claws = body_parts.shell_object(shells, matrix, "Megatherium claws")
    body = body_parts.finish_runtime(body, matrix, runtime_claws)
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

    authoring = matrix.inverted()
    unwrapping.unwrap(
        body,
        skin,
        rigid,
        final_bones,
        _region,
        BILATERAL,
        LIMB_BONE,
        lambda center, _normal, region: _face_region(center, region, authoring),
    )
    cage = body_parts.cage(
        body,
        rigid,
        {k: v for k, v in rest_bones().items() if k != "root"},
        matrix,
        MOUTH[0],
        CAGE_LARGEST,
        CAGE_LIP,
        mouth_tip=MOUTH[1],
        mouth_extrude=CAGE_MOUTH_EXTRUDE,
    )
    maps = baking.images(shading.COLOR_SIZE)
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    body.active_material.name = "Megatherium fur"
    baking.bake_maps(body, [sculpt, sculpt_claws], cage, maps, ao_distance=0.18 * scale * 1.6, ao_size=AO_SIZE)
    for obj in (sculpt, sculpt_claws, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rigging.create(root, final_bones, PARENTS, "Megatherium")
    rigging.bind(body, armature, skin, PARENTS, "Megatherium")
    motion.bake(armature, final_bones, scale)
