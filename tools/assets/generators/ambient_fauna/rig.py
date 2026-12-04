"""Light deform-only Game Rigs, skin binding and in-place clip baking for ambient fauna (ART-005, ART-006).

Authoring space follows the creature families: +Z up, -Y forward, +X the
animal's left. Clips rotate joints (and translate the few joints a species
declares) below `root`; `root` itself never moves, the client moves the
entity. Each clip is sampled at the species' key rate into its own action and
NLA strip, so the glTF exporter writes one animation per clip.
"""

from math import radians, sqrt

import bpy
from mathutils import Quaternion, Vector

ACROSS = Vector((1.0, 0.0, 0.0))  # +turn pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))  # +turn yaws a forward-pointing bone toward the animal's left
FORWARD = Vector((0.0, -1.0, 0.0))  # +turn rolls the animal's left side up


def create(root, bones, parents, label):
    """One armature `rig` under `root` with the family joints at their rest heads and tails."""
    armature = bpy.data.objects.new("rig", bpy.data.armatures.new(f"{label} Game Rig"))
    armature.parent = root
    bpy.context.collection.objects.link(armature)
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent in parents.items():
        bone = armature.data.edit_bones.new(name)
        bone.head, bone.tail = (Vector(point) for point in bones[name])
        direction = (bone.tail - bone.head).normalized()
        hint = Vector((0.0, 0.0, 1.0)) if abs(direction.z) < 0.8 else Vector((0.0, -1.0, 0.0))
        bone.align_roll(hint)
        if parent:
            bone.parent = armature.data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    for bone in armature.pose.bones:
        bone.rotation_mode = "QUATERNION"
    return armature


def bind(body, armature, weights, label):
    """Parent the mesh to the rig and write the skin influences as vertex groups."""
    body.parent = armature
    modifier = body.modifiers.new(f"{label} Skin", "ARMATURE")
    modifier.object = armature
    groups = {}
    for index, influences in enumerate(weights):
        for name, weight in influences:
            if name not in groups:
                groups[name] = body.vertex_groups.new(name=name)
            groups[name].add([index], weight, "REPLACE")


class Pose:
    """Pose-bone helpers; axes are armature rest-space directions."""

    def __init__(self, armature, rest):
        self.armature = armature
        self.bones = armature.pose.bones
        self.rest = rest

    def reset(self):
        for bone in self.bones:
            bone.rotation_quaternion = Quaternion()
            bone.location = Vector()

    def turn(self, name, axis, degrees):
        if abs(degrees) < 1e-9:
            return
        bone = self.bones[name]
        local = bone.bone.matrix_local.to_quaternion().inverted() @ Vector(axis)
        bone.rotation_quaternion = bone.rotation_quaternion @ Quaternion(local.normalized(), radians(degrees))

    def rotate(self, name, quaternion):
        """Compose a rotation given in armature rest space onto the bone (relative to its parent)."""
        bone = self.bones[name]
        rest = bone.bone.matrix_local.to_quaternion()
        bone.rotation_quaternion = bone.rotation_quaternion @ (rest.inverted() @ quaternion @ rest)

    def move(self, name, vector):
        bone = self.bones[name]
        bone.location = bone.location + bone.bone.matrix_local.to_quaternion().inverted() @ Vector(vector)

    def _set_world(self, bone, parent_rotation, wanted):
        rest = bone.parent.bone.matrix_local.to_quaternion().inverted() @ bone.bone.matrix_local.to_quaternion()
        bone.rotation_quaternion = (parent_rotation @ rest).inverted() @ wanted

    def two_bone(self, upper, lower, target, pole=None):
        """Aim `upper` and `lower` so the end of `lower` reaches `target` (armature space).

        The bend stays in the plane of the rest pose (or of `pole`). Returns the
        world rotation of `lower` so a child can be set after it.
        """
        bpy.context.view_layer.update()
        up_bone, low_bone = self.bones[upper], self.bones[lower]
        hip_rest, knee_rest = (Vector(p) for p in self.rest[upper])
        _, ankle_rest = (Vector(p) for p in self.rest[lower])
        hip = up_bone.head.copy()
        first, second = (knee_rest - hip_rest).length, (ankle_rest - knee_rest).length
        reach = Vector(target) - hip
        direction = reach.normalized()
        distance = min(first + second - 1e-5, max(abs(first - second) + 1e-5, reach.length))
        bend_hint = Vector(pole) if pole is not None else knee_rest - hip_rest
        bend = bend_hint - direction * bend_hint.dot(direction)
        if bend.length < 1e-9:
            bend = (knee_rest - hip_rest) - direction * (knee_rest - hip_rest).dot(direction)
        bend.normalize()
        along = (first * first - second * second + distance * distance) / (2 * distance)
        knee = hip + direction * along + bend * sqrt(max(0.0, first * first - along * along))
        ankle = hip + direction * distance

        def aim(bone, old, new):
            return old.rotation_difference(new) @ bone.bone.matrix_local.to_quaternion()

        upper_rotation = aim(up_bone, knee_rest - hip_rest, knee - hip)
        lower_rotation = aim(low_bone, ankle_rest - knee_rest, ankle - knee)
        self._set_world(up_bone, up_bone.parent.matrix.to_quaternion(), upper_rotation)
        self._set_world(low_bone, upper_rotation, lower_rotation)
        return lower_rotation

    def orient(self, name, parent_rotation, wanted):
        """Give `name` the armature-space rotation `wanted` under a parent rotation."""
        self._set_world(self.bones[name], parent_rotation, wanted)

    def rest_rotation(self, name):
        return self.bones[name].bone.matrix_local.to_quaternion()


def bake(armature, rest, clips, fps, moving=("pelvis",)):
    """Sample each clip into an action and NLA strip.

    `clips` maps clip name -> (frame count, loop flag, pose function). The
    pose function receives (pose, phase, frame) with phase in [0, 1]; a loop
    samples frame 0..count with the last frame equal to the first. Bones in
    `moving` also key their location. Returns {clip: seconds}.
    """
    scene = bpy.context.scene
    scene.render.fps = fps
    scene.render.fps_base = 1.0
    state = armature.animation_data_create()
    pose = Pose(armature, rest)
    durations = {}
    for clip, (count, _loop, pose_frame) in clips.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        for index in range(count + 1):
            pose.reset()
            pose_frame(pose, index / count, index)
            for bone in pose.bones:
                if bone.name == "root":
                    continue
                bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
                if bone.name in moving:
                    bone.keyframe_insert("location", frame=index + 1, group=bone.name)
        _linear(action)
        track = state.nla_tracks.new()
        track.name = clip
        strip = track.strips.new(clip, 1, action)
        strip.name = clip
        if strip.action_slot is None and strip.action_suitable_slots:
            strip.action_slot = strip.action_suitable_slots[0]
        state.action = None
        durations[clip] = count / fps
    pose.reset()
    state.use_nla = True
    bpy.context.view_layer.update()
    return durations


def _linear(action):
    """Keys are dense samples: linear interpolation reproduces them exactly."""
    curves = []
    if hasattr(action, "fcurves") and len(action.fcurves):
        curves = list(action.fcurves)
    else:
        for layer in getattr(action, "layers", []):
            for strip in layer.strips:
                for bag in getattr(strip, "channelbags", []):
                    curves.extend(bag.fcurves)
    for curve in curves:
        for point in curve.keyframe_points:
            point.interpolation = "LINEAR"


def mirror(side):
    """Sign for yaw and roll on the given side (`l` = +1, `r` = -1)."""
    return 1.0 if side == "l" else -1.0
