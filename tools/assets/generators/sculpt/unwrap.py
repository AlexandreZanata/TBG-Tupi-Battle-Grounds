"""Region-seamed UVs for sculpted runtime meshes (ART-009).

Whole-animal islands pack badly (about 30% of the atlas). Seams follow the
anatomy instead: region borders from the skin's dominant joint, the dorsal
and ventral midline of bilateral regions, and one medial cut down each limb.
Rigid shells (claws, teeth) get small automatic islands.
"""

from math import atan2, radians

import bmesh
import bpy
from mathutils import Vector


def _limb_angle(point, head, tail, side):
    axis = (tail - head).normalized()
    medial = Vector((-1.0 if side == "l" else 1.0, 0.0, 0.0))
    reference = (medial - axis * medial.dot(axis)).normalized()
    other = axis.cross(reference)
    offset = point - head
    return atan2(offset.dot(other), offset.dot(reference))


def _seams(data, regions, rigid, bones, bilateral, limb_bone):
    for edge in data.edges:
        faces = [face for face in edge.link_faces if face.index not in rigid]
        if len(faces) != 2:
            continue
        first, second = (regions[face.index] for face in faces)
        if first != second:
            edge.seam = True
            continue
        kind, side = first.rsplit("_", 1)
        if kind in bilateral:
            continue
        a, b = (vertex.co for vertex in edge.verts)
        head, tail = bones[f"{limb_bone[kind]}_{side}"]
        angles = (_limb_angle(a, head, tail, side), _limb_angle(b, head, tail, side))
        edge.seam = min(angles) < 0.0 < max(angles) and max(angles) - min(angles) < 1.5


def unwrap(obj, skin, rigid, bones, region_of, bilateral, limb_bone, face_region=None):
    """Seam, unwrap and pack `obj`.

    `region_of(influences)` names a vertex's region; regions in `bilateral`
    split at the midline, every other region is `<kind>_<side>` and gets a
    medial seam along the joint `limb_bone[kind]`. `rigid` holds the shell
    vertex indices. `face_region(center, normal, region)` may rename a face's
    region from its position, so a shape that wraps far around one joint (a
    blunt muzzle) gets its own islands instead of crowding into a corner of
    a larger one.
    """
    data = bmesh.new()
    data.from_mesh(obj.data)
    data.faces.ensure_lookup_table()
    vertex_region = [region_of(influences) for influences in skin]
    regions, rigid_faces = {}, set()
    for face in data.faces:
        indices = [vertex.index for vertex in face.verts]
        if all(index in rigid for index in indices):
            rigid_faces.add(face.index)
        labels = [vertex_region[index] for index in indices]
        region = max(sorted(set(labels)), key=labels.count)
        if face_region is not None:
            region = face_region(face.calc_center_median(), face.normal, region)
        if region in bilateral:
            # Splitting trunk faces by side puts a seam on the dorsal and ventral midline.
            region += "_l" if face.calc_center_median().x > 0.0 else "_r"
        regions[face.index] = region
    _seams(data, regions, rigid_faces, bones, bilateral, limb_bone)
    for face in data.faces:
        face.select_set(face.index not in rigid_faces)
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
