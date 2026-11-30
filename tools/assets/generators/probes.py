"""Fixture templates: the orientation probe and the rig probe (ART-011-I05, AF02).

Both are tiny, deliberately plain meshes whose only job is to prove the
pipeline: axes and handedness for the first, skin, clips and sockets for the
second. Authoring space is Blender's: +Z up, front toward -Y, left toward +X.
"""

import math

import bmesh
import bpy
from mathutils import Matrix, Quaternion

_UV_QUAD = ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0))


def _link(obj, parent=None):
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = parent
    return obj


def _material(name, color):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    material.use_backface_culling = True  # exported single-sided (ART-009-I03)
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*color, 1.0)
    shader.inputs["Roughness"].default_value = 0.8
    shader.inputs["Metallic"].default_value = 0.0
    return material


def _add_box(mesh, low, high):
    corners = [
        mesh.verts.new((x, y, z))
        for z in (low[2], high[2]) for y in (low[1], high[1]) for x in (low[0], high[0])
    ]
    for a, b, c, d in ((0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)):
        mesh.faces.new((corners[a], corners[b], corners[c], corners[d]))


def _finish_mesh(mesh, name, material):
    """Outward normals, one unit-quad UV layout per face, one material."""
    bmesh.ops.recalc_face_normals(mesh, faces=mesh.faces[:])
    layer = mesh.loops.layers.uv.new("UVMap")
    for face in mesh.faces:
        for loop, uv in zip(face.loops, _UV_QUAD):
            loop[layer].uv = uv
    data = bpy.data.meshes.new(name)
    mesh.to_mesh(data)
    mesh.free()
    data.materials.append(material)
    return bpy.data.objects.new(name, data)


def build_orientation_probe(_recipe):
    """A body cube with three arms of different lengths and four named markers."""
    root = _link(bpy.data.objects.new("asset_root", None))
    mesh = bmesh.new()
    _add_box(mesh, (-0.1, -0.1, -0.1), (0.1, 0.1, 0.1))
    _add_box(mesh, (-0.05, -1.0, -0.05), (0.05, 0.0, 0.05))  # front arm, 1.0 m toward -Y
    _add_box(mesh, (-0.05, -0.05, 0.0), (0.05, 0.05, 2.0))  # up arm, 2.0 m toward +Z
    _add_box(mesh, (0.0, -0.05, -0.05), (0.5, 0.05, 0.05))  # left arm, 0.5 m toward +X
    _link(_finish_mesh(mesh, "body", _material("probe_orientation", (0.85, 0.55, 0.15))), root)
    markers = {
        "probe_origin": (0.0, 0.0, 0.0),
        "probe_front": (0.0, -1.0, 0.0),
        "probe_up": (0.0, 0.0, 2.0),
        "probe_left": (0.5, 0.0, 0.0),
    }
    for name, location in markers.items():
        _link(bpy.data.objects.new(name, None), root).location = location


def _tube(length, half_width, rings_per_segment):
    """A closed square tube along +Z with edge loops at and around each joint."""
    mesh = bmesh.new()
    ring_count = 3 * rings_per_segment + 1
    offsets = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    rings = [
        [mesh.verts.new((x * half_width, y * half_width, ring * length / rings_per_segment)) for x, y in offsets]
        for ring in range(ring_count)
    ]
    for lower, upper in zip(rings, rings[1:]):
        for side in range(4):
            mesh.faces.new((lower[side], lower[(side + 1) % 4], upper[(side + 1) % 4], upper[side]))
    mesh.faces.new(reversed(rings[0]))
    mesh.faces.new(rings[-1])
    return mesh


def _weight(height, length, bone_index):
    """Linear blend across a half-segment band centered on each joint."""
    lower_joint, upper_joint = bone_index * length, (bone_index + 1) * length
    rise = min(max(0.5 + (height - lower_joint) / (length / 2), 0.0), 1.0) if bone_index else 1.0
    fall = min(max(0.5 - (height - upper_joint) / (length / 2), 0.0), 1.0) if bone_index < 2 else 1.0
    return min(rise, fall)


def _keyframe_clip(rig, name, frames, poses):
    """Key quaternion poses on one action and stash it on its own NLA track."""
    action = bpy.data.actions.new(name)
    rig.animation_data.action = action
    for frame, angles in zip(frames, poses):
        for bone_name, degrees in angles.items():
            bone = rig.pose.bones[bone_name]
            bone.rotation_quaternion = Quaternion((1.0, 0.0, 0.0), math.radians(degrees))
            bone.keyframe_insert("rotation_quaternion", frame=frame)
    for bone in rig.pose.bones:
        bone.rotation_quaternion = Quaternion()
    strip = rig.animation_data.nla_tracks.new().strips.new(name, int(frames[0]), action)
    strip.name = name
    rig.animation_data.nla_tracks[-1].name = name
    # Blender 4.4+ binds strips to an action slot; older builds have no such field.
    if getattr(strip, "action_slot", "absent") is None and strip.action_suitable_slots:
        strip.action_slot = strip.action_suitable_slots[0]
    rig.animation_data.action = None


def build_rig_probe(recipe):
    """Three bones under a root, a blended tube, two looping clips and one socket."""
    length = recipe["sections"]["dimensions"]["segment_length_m"]
    root = _link(bpy.data.objects.new("asset_root", None))
    rig = _link(bpy.data.objects.new("rig", bpy.data.armatures.new("rig")), root)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    parent = rig.data.edit_bones.new("root")
    parent.head, parent.tail = (0.0, 0.0, 0.0), (0.0, 0.05, 0.0)
    for index in range(3):
        bone = rig.data.edit_bones.new(f"seg_{index + 1:02d}")
        bone.head, bone.tail = (0.0, 0.0, index * length), (0.0, 0.0, (index + 1) * length)
        bone.parent = parent
        parent = bone
    bpy.ops.object.mode_set(mode="OBJECT")

    body = _link(_finish_mesh(_tube(length, 0.06, 4), "body", _material("probe_rig", (0.25, 0.6, 0.45))), rig)
    groups = [body.vertex_groups.new(name=f"seg_{index + 1:02d}") for index in range(3)]
    for vertex in body.data.vertices:
        weights = [_weight(vertex.co.z, length, index) for index in range(3)]
        total = sum(weights)
        for group, weight in zip(groups, weights):
            if weight > 0.0:
                group.add([vertex.index], weight / total, "REPLACE")
    body.modifiers.new("Armature", "ARMATURE").object = rig

    socket = _link(bpy.data.objects.new("socket_tip", None), rig)
    socket.parent_type, socket.parent_bone = "BONE", "seg_03"
    bpy.context.view_layer.update()
    socket.matrix_world = Matrix.Translation((0.0, 0.0, 3 * length))

    rig.animation_data_create()
    _keyframe_clip(rig, "Idle", (1, 16, 31, 46, 61), [{"seg_03": angle} for angle in (0, 5, 0, -5, 0)])
    _keyframe_clip(rig, "Wave", (1, 9, 16, 24, 31),
                   [{"seg_02": angle, "seg_03": angle} for angle in (0, 30, 0, -30, 0)])
