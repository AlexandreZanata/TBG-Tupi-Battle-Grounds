"""Stylized Realism AAA Ankylosaurus Tank Mount: sculpt in Blender, ship baked GLB.

Pipeline:
1. Half-size anatomical quadruped skeleton (`skeleton.py`) + armored carapace SDF (`flesh.py`)
2. Crisp rigid bony shells for 4 skull horns, sweeping flank spikes, dorsal keel osteoderms
   and heavy blunt claws (`armor.py`)
3. Decimated runtime body (`~5200` tris) joined with rigid armor shells (`~1800` tris -> ~7000 total)
4. Region-seamed UVs + Cycles bake of 1024 px color/normal and 512 px ORM (`shading.py`)
5. 26-bone Game Rig (`ankylosaurus_tank_v1`), unit-scale `socket_saddle`/`socket_rider` nestled
   cleanly in the contoured dorsal saddle cradle, and 8 baked 30 Hz clips (`motion.py`)
"""

import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import mounting
from generators.quadruped import body as body_parts
from generators.sculpt import bake as baking, rigging, skinning, surface, unwrap as unwrapping

from . import armor, flesh, motion, shading
from .flesh import MOUTH
from .skeleton import PARENTS, bones as rest_bones

SCULPT_VOXEL = 0.0040
RUNTIME_SOURCE_VOXEL = 0.0062
BODY_TRIANGLES = 5200
AO_SIZE = 512
LIP = 0.0055
CHEEK = 0.045
CAGE_LARGEST = 0.036
CAGE_LIP = (0.040, 0.028)
CAGE_MOUTH_EXTRUDE = 0.010

REGIONS = {
    "head": "head",
    "jaw": "head",
    "neck": "neck",
    "spine_02": "chest",
    "spine_01": "barrel",
    "pelvis": "rump",
    "tail_01": "tail",
    "tail_02": "tail",
    "tail_03": "club",
}
BILATERAL = {"head", "neck", "chest", "barrel", "rump", "tail", "club"}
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


def _landmarks(prims, matrix):
    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            outward = center + Vector((sign * prim.radii[0] * 0.85, -prim.radii[0] * 0.45, prim.radii[0] * 0.15))
            eyes.append((tuple(matrix @ center), tuple(matrix @ outward)))
    scale = matrix.to_scale().x
    return {
        "eyes": eyes,
        "eye_radius": next(prim.radii[0] for prim in prims if prim.tags.get("eye")) * scale,
        "carapace_z": (matrix @ Vector((0.0, 0.0, 0.47))).z,
        "belly_z": (matrix @ Vector((0.0, 0.0, 0.34))).z,
        "club_y": (matrix @ Vector((0.0, 0.91, 0.34))).y,
        "beak_y": (matrix @ Vector((0.0, -0.71, 0.36))).y,
        "foot_z": (matrix @ Vector((0.0, 0.0, 0.05))).z,
    }


def _sockets(armature, body, bones):
    """Place `socket_saddle` flush in the contoured dorsal saddle cradle along `spine_01`."""
    hip, chest = bones["spine_01"]
    # Seat sits squarely at the chest end of `spine_01` (`y ~ -0.02` authoring = contoured waist!)
    station = hip.lerp(chest, 0.96)
    top = None
    for reach in (0.04, 0.08, 0.14):
        near = [
            vertex.co.z
            for vertex in body.data.vertices
            if abs(vertex.co.x) < reach and abs(vertex.co.y - station.y) < 0.05
        ]
        if near:
            top = max(near)
            break
    bpy.context.view_layer.update()
    points = {
        "socket_saddle": Vector((0.0, station.y, top)),
        "socket_rider": Vector((0.0, station.y, top + mounting.SADDLE_SEAT_M)),
    }
    for name, point in points.items():
        socket = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(socket)
        socket.parent = armature
        socket.parent_type, socket.parent_bone = "BONE", "spine_01"
        bpy.context.view_layer.update()
        socket.matrix_world = Matrix.Translation(point)
        bpy.context.view_layer.update()
        # Strip bone-parent decomposition drift so glTF exports exact unit scale (ART-007-I03).
        loc, rot, _ = (socket.matrix_parent_inverse @ socket.matrix_basis).decompose()
        socket.matrix_parent_inverse = Matrix()
        socket.location = loc
        socket.rotation_mode = "QUATERNION"
        socket.rotation_quaternion = rot.normalized()
        socket.scale = (1.0, 1.0, 1.0)
    return points


def build(recipe, out_dir=None):
    """Build Creature Realism Ankylosaurus (`ankylosaurus_tank_v1`, LOD0-LOD2)."""
    from generators.creature_realism import ankylosaurus as cr_ankylosaurus
    return cr_ankylosaurus.build(recipe, out_dir=out_dir)


def build_legacy_sr(recipe):
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    prims = flesh.primitives()
    shells = armor.build()

    body = body_parts.runtime(prims, "ankylosaurus_body", "Ankylosaurus runtime", RUNTIME_SOURCE_VOXEL, BODY_TRIANGLES)
    heights = [v.co.z for v in body.data.vertices] + [v[2] for v in shells.vertices]
    depths = [v.co.y for v in body.data.vertices] + [v[1] for v in shells.vertices]
    ground = min(heights)
    scale = anatomy["length_m"] / (max(depths) - min(depths))
    matrix = Matrix.Scale(scale, 4) @ Matrix.Translation((0.0, 0.0, -ground))
    landmarks = _landmarks(prims, matrix)

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)

    sculpt = surface.link("sculpt", surface.field_mesh("Ankylosaurus sculpt", prims, SCULPT_VOXEL))
    sculpt.data.transform(matrix)
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.modifiers.new("smooth sculpt", "SUBSURF").levels = 1
    sculpt.data.materials.append(shading.hide_material(appearance, landmarks, recipe["seed"]))

    sculpt_armor = body_parts.shell_object(shells, matrix, "Ankylosaurus armor sculpt")
    sculpt_armor.data.materials.append(shading.armor_material(appearance, landmarks, recipe["seed"]))

    runtime_armor = body_parts.shell_object(shells, matrix, "Ankylosaurus armor")
    body = body_parts.finish_runtime(body, matrix, runtime_armor)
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
    body.active_material.name = "Ankylosaurus armor"
    baking.bake_maps(body, [sculpt, sculpt_armor], cage, maps, ao_distance=0.14 * scale * 1.6, ao_size=AO_SIZE)
    for obj in (sculpt, sculpt_armor, cage):
        bpy.data.objects.remove(obj)

    final_bones["root"] = (Vector((0, 0, 0)), Vector((0, 0.10, 0)))
    armature = rigging.create(root, final_bones, PARENTS, "Ankylosaurus")
    rigging.bind(body, armature, skin, PARENTS, "Ankylosaurus")
    _sockets(armature, body, final_bones)
    motion.bake(armature, final_bones, scale)
