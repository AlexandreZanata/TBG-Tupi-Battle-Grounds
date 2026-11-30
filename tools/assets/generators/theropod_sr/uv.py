"""Region-seamed UVs for the runtime theropod (ART-009).

Whole-animal islands pack badly (about 30% of the atlas). Seams follow the
anatomy instead: region borders from the skin's dominant joint, the dorsal
and ventral midline of the trunk, and one medial cut down each limb. Keratin
shells get small automatic islands. The result packs at roughly double the
texel density with seams where the animal folds or faces away.
"""

from math import atan2, radians

import bmesh
import bpy
from mathutils import Vector

REGIONS = {
    "head": "head", "jaw": "head",
    "neck_01": "neck", "neck_02": "neck",
    "spine_01": "torso", "spine_02": "torso", "pelvis": "torso",
    "tail_01": "tail_root", "tail_02": "tail_root", "tail_03": "tail_root",
    "tail_04": "tail_tip", "tail_05": "tail_tip", "tail_06": "tail_tip",
}
BILATERAL = {"head", "neck", "torso", "tail_root", "tail_tip"}


def _region(influences):
    bone = max(influences, key=lambda item: item[1])[0]
    if bone in REGIONS:
        return REGIONS[bone]
    side = bone[-1]
    for prefix, name in (("thigh", "thigh"), ("shin", "shin"), ("foot", "foot"), ("toe", "foot"),
                         ("arm", "arm"), ("forearm", "arm"), ("hand", "hand")):
        if bone.startswith(prefix + "_"):
            return f"{name}_{side}"
    return "torso"


def _limb_angle(point, head, tail, side):
    axis = (tail - head).normalized()
    medial = Vector((-1.0 if side == "l" else 1.0, 0.0, 0.0))
    reference = (medial - axis * medial.dot(axis)).normalized()
    other = axis.cross(reference)
    offset = point - head
    return atan2(offset.dot(other), offset.dot(reference))


def _seams(data, regions, keratin, bones):
    limb_bone = {"thigh": "thigh", "shin": "shin", "foot": "foot", "arm": "arm", "hand": "forearm"}
    for edge in data.edges:
        faces = [face for face in edge.link_faces if face.index not in keratin]
        if len(faces) != 2:
            continue
        first, second = (regions[face.index] for face in faces)
        if first != second:
            edge.seam = True
            continue
        kind, side = first.rsplit("_", 1)
        if kind in BILATERAL:
            continue
        a, b = (vertex.co for vertex in edge.verts)
        head, tail = bones[f"{limb_bone[kind]}_{side}"]
        angles = (_limb_angle(a, head, tail, side), _limb_angle(b, head, tail, side))
        edge.seam = min(angles) < 0.0 < max(angles) and max(angles) - min(angles) < 1.5


def unwrap(obj, skin, keratin, bones):
    """Seam, unwrap and pack `obj`; `keratin` holds the rigid shell vertex indices."""
    data = bmesh.new()
    data.from_mesh(obj.data)
    data.faces.ensure_lookup_table()
    vertex_region = [_region(influences) for influences in skin]
    regions, keratin_faces = {}, set()
    for face in data.faces:
        indices = [vertex.index for vertex in face.verts]
        if all(index in keratin for index in indices):
            keratin_faces.add(face.index)
        labels = [vertex_region[index] for index in indices]
        region = max(sorted(set(labels)), key=labels.count)
        if region in BILATERAL:
            # Splitting trunk faces by side puts a seam on the dorsal and ventral midline.
            region += "_l" if face.calc_center_median().x > 0.0 else "_r"
        regions[face.index] = region
    _seams(data, regions, keratin_faces, bones)
    for face in data.faces:
        face.select_set(face.index not in keratin_faces)
    data.to_mesh(obj.data)
    data.free()

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=True, correct_aspect=True, margin=0.0)
    bpy.ops.mesh.select_all(action="INVERT")
    bpy.ops.uv.smart_project(angle_limit=radians(66), island_margin=0.0, area_weight=0.0,
                             correct_aspect=True, scale_to_bounds=False)
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(margin=0.004, rotate=True, shape_method="CONCAVE", scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")
