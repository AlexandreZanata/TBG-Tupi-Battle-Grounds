"""Stylized Realism base human: sculpt in Blender, ship a baked runtime mesh (AF06).

The pipeline of the SR creatures (docs/sr/PIPELINE.md): anatomical skeleton
-> distance-field masses -> OpenVDB sculpt -> decimated runtime mesh ->
region-seamed UVs -> Cycles bakes of color, normal, roughness and occlusion
-> Game Rig with ownership skin weights and the clip library.

The runtime surface is decimated once from the reference body; a body
variation then moves its vertices through their skin weights (`Warp`), so
every variation shares the family's triangles, UVs and joints (ART-004-I05).
"""

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

from generators import humanoid_digits
from generators.humanoid_family import PARENTS
from generators.quadruped import body as body_parts
from generators.sculpt import bake as baking, rigging, skinning, surface, unwrap as unwrapping
from generators.sculpt.sdf import Prim

from . import flesh, motion, shading, wardrobe
from .skeleton import BODY_BONES, Warp, bones as reference_bones, landmarks as reference_landmarks, warped_bones

SCULPT_VOXEL = 0.003
RUNTIME_SOURCE_VOXEL = 0.005
BODY_TRIANGLES = 4700
# Each published costume keeps its original torso surface, body UVs and seat contact. Outfit 6 is the
# Living Identity canonical (ART-016): no hair or gear patches, so its shape targets get a finer body.
SURVIVOR_BODY_TRIANGLES = (6510, 8508, 7378, 7100, 7874, 8332, 11000)
AO_SIZE = 512
REGIONS = {"head": "head", "neck": "neck", "spine_03": "chest", "spine_02": "chest", "spine_01": "belly",
           "pelvis": "hips"}
BILATERAL = {"head", "face", "neck", "chest", "belly", "hips"}
LIMBS = (("clavicle", "upperarm"), ("upperarm", "upperarm"), ("forearm", "forearm"), ("hand", "hand"),
         ("thumb", "hand"), ("index", "hand"), ("middle", "hand"), ("ring", "hand"), ("pinky", "hand"),
         ("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"))
LIMB_BONE = {"upperarm": "upperarm", "forearm": "forearm", "hand": "hand", "thigh": "thigh", "shin": "shin",
             "foot": "foot"}
# The face gets its own islands so the front of the head is not crushed at the edge of the head island.
FACE_FRONT_Y = -0.035
MOUTH = (0.0, -0.096, 1.597)


def _region(influences):
    return body_parts.region(influences, REGIONS, LIMBS)


def _face_region(center, _normal, region):
    return "face" if region == "head" and center.y < FACE_FRONT_Y and center.z > 1.50 else region


def _closest_on_bone(point, head, tail):
    axis = tail - head
    t = min(1.0, max(0.0, (point - head).dot(axis) / max(axis.length_squared, 1e-12)))
    return head + axis * t


def _warp_point(point, influences, warp, bones):
    """A reference vertex moved through its joints: torso widths, limb shifts and girth."""
    moved = Vector()
    for bone, weight in influences:
        target = point.copy()
        if bone not in BODY_BONES:
            center = _closest_on_bone(point, *bones[bone])
            target = center + (point - center) * warp.build
        moved += warp.point(bone, target) * weight
    return moved


def _warp_prims(prims, warp, bones):
    """Masses for the variation's sculpt: centers follow their first joint, radii the girth."""
    result = []
    for prim in prims:
        bone = prim.bones[0] if prim.bones else "head"
        limb = bone not in BODY_BONES
        girth = warp.scale * (warp.build if limb else 1.0)
        across = warp.width(prim.a[2]) if not limb else 1.0
        result.append(Prim(prim.kind, tuple(warp.point(bone, prim.a)), tuple(warp.point(bone, prim.b)),
                           prim.r1 * girth, prim.r2 * girth, prim.aspect,
                           (prim.radii[0] * girth * across, prim.radii[1] * girth, prim.radii[2] * girth),
                           prim.axis, prim.up, prim.k * warp.scale, prim.subtract, prim.bones, prim.group, prim.root,
                           prim.tags))
    return result


def _crotch(body):
    """The seat contact: the lowest torso point between the thighs."""
    low = [vertex.co for vertex in body.data.vertices
           if abs(vertex.co.x) < 0.012 and abs(vertex.co.y - 0.01) < 0.05 and 0.6 < vertex.co.z < 1.0]
    return min(low, key=lambda point: point.z)


def _landmarks(warp, ground, prims):
    p = reference_landmarks()

    def at(bone, name):
        return warp.point(bone, p[name]) - Vector((0.0, 0.0, ground))

    def z(bone, value):
        return (warp.point(bone, (0.0, 0.0, value)) - Vector((0.0, 0.0, ground))).z

    eyes = []
    for prim in prims:
        sign = prim.tags.get("eye")
        if sign:
            center = Vector(prim.a)
            eyes.append((tuple(center), tuple(center + Vector((0.0, -prim.radii[0] * 0.95, 0.0)))))
    head = lambda value: z("head", value)  # noqa: E731
    return {
        "torso_x": 0.215 * warp.scale * warp.width(1.2),
        "armhole_x": 0.150 * warp.scale * warp.width(1.4),
        "armpit_z": z("spine_03", 1.330),
        "armhole_z": z("spine_03", 1.450),
        "neck_z": z("spine_03", 1.430),
        # A scooped neckline: garments.NECKLINE holds the same opening.
        "neck_y": (warp.point("neck", (0.0, 0.002, 1.45))).y,
        "neck_r": 0.082 * warp.scale,
        "hem_z": z("pelvis", 0.770),
        "belt_z": z("pelvis", 1.035),
        "wrap_low_z": at("shin_l", "ankle_l").z + 0.04 * warp.scale,
        "wrap_high_z": at("shin_l", "knee_l").z - 0.10 * warp.scale,
        "sandal_z": 0.050 * warp.scale,
        "bracer_x": (abs(at("forearm_l", "elbow_l").x) + 0.08 * warp.scale, abs(at("forearm_l", "wrist_l").x)),
        "armband_x": abs(((at("upperarm_l", "shoulder_l") + at("upperarm_l", "elbow_l")) / 2).x),
        "chin_z": head(1.530),
        "face_y": (warp.point("head", (0.0, -0.095, 1.65))).y,
        "hair_front_z": head(1.693),
        "hair_back_z": head(1.590),
        "brow_z": head(1.683),
        "cheek_z": head(1.640),
        "mouth": tuple(warp.point("head", MOUTH) - Vector((0.0, 0.0, ground))),
        "eyes": eyes,
        "eye_radius": flesh.EYE_RADIUS * warp.scale,
        "ears": [tuple(Vector(prim.a)) for prim in prims if prim.tags.get("ear")],
    }


def _sockets(armature, rest, seat):
    """ART-007 humanoid sockets, keeping the asset axes; the seat is the saddle contact."""
    def mid(a, b, t=0.5):
        return a.lerp(b, t)

    points = {
        "socket_seat": ("pelvis", seat),
        "socket_weapon_left": ("hand_l", mid(*rest["hand_l"], 0.60) + Vector((-0.014, -0.012, 0.004))),
        "socket_weapon_right": ("hand_r", mid(*rest["hand_r"], 0.62) + Vector((0.014, -0.016, 0.004))),
        "socket_head": ("head", rest["head"][1].copy()),
        "socket_back": ("spine_03", rest["spine_03"][0] + Vector((0.0, 0.11, 0.06))),
        "socket_hip": ("pelvis", rest["thigh_l"][0] + Vector((0.08, 0.0, 0.07))),
    }
    points["socket_saddle"] = points["socket_seat"]
    points["socket_grip_left"] = points["socket_weapon_left"]
    points["socket_grip_right"] = points["socket_weapon_right"]
    # ART-015 palm frames: the hollow of the palm, +Y out of the palm and +Z along the fingers in glTF.
    frames = {}
    for side, s in (("l", 1.0), ("r", -1.0)):
        wrist, knuckle = rest[f"hand_{side}"]
        # The hand is sculpted at the reference size; a variation scales it with the whole body.
        scale = (knuckle - wrist).length / humanoid_digits.HAND_LENGTH_M
        offset, axes = humanoid_digits.palm_frame(s, (0.0, 0.0, 0.0))
        points[f"socket_palm_{side}"] = (f"hand_{side}", wrist + Vector(offset) * scale)
        frames[f"socket_palm_{side}"] = Matrix([Vector(axis) for axis in axes]).transposed()
    bpy.context.view_layer.update()
    for name, (bone, point) in points.items():
        socket = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(socket)
        socket.parent = armature
        socket.parent_type, socket.parent_bone = "BONE", bone
        bpy.context.view_layer.update()
        rotation = frames[name].to_4x4() if name in frames else Matrix()
        socket.matrix_world = Matrix.Translation(point) @ rotation


def build(recipe, study_triangles=None, study_sculpt_path=None, baked=None):
    """`baked(body, sculpt, cage, marks)` runs after the body bake, while the sculpt and cage still exist."""
    anatomy = recipe["sections"]["anatomy"]
    appearance = recipe["sections"]["appearance"]
    warp = Warp(anatomy)
    pilot = bool(anatomy.get("survivor"))
    patch = None
    triangles = BODY_TRIANGLES
    if pilot:
        from . import survivor

        prims = survivor.masses(appearance, anatomy)
        patch = survivor.geometry(anatomy, detail=2, outfit=int(appearance["outfit"]), prims=prims)
        triangles = SURVIVOR_BODY_TRIANGLES[int(appearance["outfit"])]
        if study_triangles is not None:
            triangles = study_triangles - sum(len(face) - 2 for face in patch.faces)
        if triangles < 850:
            raise ValueError("The articulated patches leave too few triangles for the body")
    else:
        prims = flesh.primitives() + wardrobe.masses(int(appearance["outfit"]))
    rest_reference = reference_bones()

    body = body_parts.runtime(prims, "human_body", "Human runtime", RUNTIME_SOURCE_VOXEL, triangles)
    body = body_parts.finish_runtime(body, Matrix())
    if pilot:
        from .survivor.cleanup import clean_body

        clean_body(body.data)
        body.data.name = "Survivor runtime"
    reference = np.array([tuple(vertex.co) for vertex in body.data.vertices])
    # Keep humanoid root-junction membership at `MEMBERSHIP` so `identity_human` preserves the exact
    # ART-016/ART-017 canonical UV-seam and vertex layout hash anchored by all published wear modules.
    skin = skinning.skin(reference, prims, rest_reference, root_membership=skinning.MEMBERSHIP)
    # Islands are cut on the reference body, so every variation shares its UVs too.
    reference_rig = dict(rest_reference)
    reference_rig["root"] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
    unwrapping.unwrap(body, skin, set(), reference_rig, _region, BILATERAL, LIMB_BONE, face_region=_face_region)
    for vertex, influences in zip(body.data.vertices, skin):
        vertex.co = _warp_point(vertex.co.copy(), influences, warp, rest_reference)
    ground = min(vertex.co.z for vertex in body.data.vertices)
    for vertex in body.data.vertices:
        vertex.co.z -= ground
    body.data.update()
    final_bones = {name: (head - Vector((0, 0, ground)), tail - Vector((0, 0, ground)))
                   for name, (head, tail) in warped_bones(warp).items()}
    final_bones["root"] = (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0)))
    variation = _warp_prims(prims, warp, rest_reference)
    for prim in variation:
        prim.a = (prim.a[0], prim.a[1], prim.a[2] - ground)
        prim.b = (prim.b[0], prim.b[1], prim.b[2] - ground)
    marks = _landmarks(warp, ground, variation)
    if pilot:
        # The original procedural shader samples its eye mask above this headless torso; authored eyes use the atlas.
        marks["eyes"] = [(tuple(warp.point("head", (0, -.08, 1.66))), tuple(warp.point("head", (0, -.093, 1.66))))]

    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    sculpt = surface.link("sculpt", surface.field_mesh("Human sculpt", variation, SCULPT_VOXEL))
    for polygon in sculpt.data.polygons:
        polygon.use_smooth = True
    sculpt.modifiers.new("smooth sculpt", "SUBSURF").levels = 1
    sculpt.data.materials.append(shading.skin_material(appearance, marks, recipe["seed"]))
    body.parent = root
    cage = body_parts.cage(body, set(), {k: v for k, v in final_bones.items() if k != "root"}, Matrix(),
                           marks["mouth"], largest=0.012, lip=(0.02, 0.012))
    maps = baking.images(shading.COLOR_SIZE)
    bpy.data.images.remove(maps["orm"])
    maps["orm"] = baking.new_image("orm", shading.COLOR_SIZE, "Non-Color")
    body.data.materials.clear()
    body.data.materials.append(baking.runtime_material(maps))
    body.active_material.name = "Human skin"
    baking.bake_maps(body, [sculpt], cage, maps, ao_distance=0.12 * warp.scale, ao_size=shading.COLOR_SIZE)
    if study_sculpt_path:
        from .survivor.study import save_sculpt

        save_sculpt(sculpt, study_sculpt_path)
    if baked:
        baked(body, sculpt, cage, marks)
    if patch:
        from .survivor import atlas

        atlas.integrate(maps, appearance, anatomy, int(anatomy["survivor"]) - 1, recipe["seed"])
        for value in body.data.uv_layers.active.data:
            value.uv.x *= 0.5
    for obj in (sculpt, cage):
        bpy.data.objects.remove(obj)

    # Joining the facial patches replaces the mesh storage behind Blender vertex coordinate views.
    seat = _crotch(body).copy()
    armature = rigging.create(root, final_bones, PARENTS, "Human")
    rigging.bind(body, armature, skin, PARENTS, "Human")
    if patch:
        body_count = len(body.data.vertices)
        details = patch.object()
        for vertex, influences in zip(details.data.vertices, patch.skin):
            shifted = _warp_point(vertex.co.copy(), influences, warp, rest_reference)
            vertex.co = shifted - Vector((0, 0, ground))
        details.data.materials.append(body.active_material)
        if patch.filament_faces:
            from .survivor import groom
            details.data.materials.append(groom.material(appearance, recipe["seed"]))
        rigging.bind(details, armature, patch.skin, PARENTS, "Survivor patches")
        bpy.ops.object.select_all(action="DESELECT")
        body.select_set(True)
        details.select_set(True)
        bpy.context.view_layer.objects.active = body
        bpy.ops.object.join()
        body.shape_key_add(name="Neutral")
        for name, offsets in patch.expressions.items():
            block = body.shape_key_add(name=name)
            for i, movement in enumerate(offsets):
                if movement.any():
                    # All head loops have full head weight. Apply the same linear body variation to their deltas.
                    delta = Vector((movement[0] * warp.shoulders, movement[1], movement[2])) * warp.scale
                    block.data[body_count + i].co += delta
    _sockets(armature, final_bones, seat)
    motion.bake(armature, final_bones, seat, warp.scale, survivor=pilot)
