"""Shared quadruped motion: planted-foot legs, gait foot tracks and the 30 Hz bake (SR12, SR13).

Each leg is a two-bone solve to a planted ball of the foot (hind) or palm
(fore), with the sole pitched about that ball, so feet stay still while the
body moves. Gait foot tracks come from `generators.gait`, so stance feet
never slide at the registry locomotion speeds.
"""

from math import pi, radians, sin, sqrt

import bpy
from mathutils import Quaternion, Vector

from generators import gait

FPS = 30
ACROSS = Vector((1.0, 0.0, 0.0))  # +rotation pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))
FORWARD = Vector((0.0, -1.0, 0.0))
LIMBS = tuple((limb, side) for limb in ("hind", "fore") for side in ("l", "r"))


def ease(value):
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


def sample(keys, frame):
    for (first, a), (last, b) in zip(keys, keys[1:]):
        if frame <= last:
            blend = ease((frame - first) / (last - first))
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return keys[-1][1]


class Pose:
    """Pose-bone helpers in armature space at one sampled frame."""

    def __init__(self, armature, rest, scale, hip_height, reference_hip, segments):
        self.bones = armature.pose.bones
        self.rest = rest
        self.scale = scale
        self.size = hip_height / reference_hip
        self.segments = segments

    def turn(self, name, axis, degrees):
        bone = self.bones[name]
        local = bone.bone.matrix_local.to_quaternion().inverted() @ axis
        bone.rotation_quaternion = bone.rotation_quaternion @ Quaternion(local, radians(degrees))

    def move(self, name, vector):
        bone = self.bones[name]
        bone.location = bone.bone.matrix_local.to_quaternion().inverted() @ (vector * self.scale)

    def _set_world(self, bone, parent_rotation, wanted):
        rest = bone.parent.bone.matrix_local.to_quaternion().inverted() @ bone.bone.matrix_local.to_quaternion()
        bone.rotation_quaternion = (parent_rotation @ rest).inverted() @ wanted

    def ball_rest(self, limb, side):
        return Vector(self.rest[f"{self.segments[limb][2]}_{side}"][1])

    def hip(self, limb, side):
        return self.bones[f"{self.segments[limb][0]}_{side}"].head.copy()

    def leg(self, limb, side, ball_offset, sole, toes, *, stable_plane=False):
        """Plant the ball at rest + offset; pitch the sole and toes in degrees."""
        upper, lower, foot, toe = (self.bones[f"{name}_{side}"] for name in self.segments[limb])
        hip_rest, knee_rest = (Vector(point) for point in self.rest[upper.name])
        ankle_rest, ball_rest = (Vector(point) for point in self.rest[foot.name])
        ball = ball_rest + ball_offset
        ankle = ball + Quaternion(ACROSS, radians(sole)) @ (ankle_rest - ball_rest)
        hip = upper.head.copy()
        first, second = (knee_rest - hip_rest).length, (ankle_rest - knee_rest).length
        reach = ankle - hip
        direction = reach.normalized()
        distance = min(first + second - 1e-4, max(abs(first - second) + 1e-4, reach.length))
        pole = knee_rest - hip_rest
        if stable_plane:
            # The armored limbs pass through the resting upper-bone direction during travel.
            # Transport the resting bend plane rather than letting the knee flip over its reach.
            rest_axis = (ankle_rest - hip_rest).normalized()
            pole -= rest_axis * pole.dot(rest_axis)
        bend = (pole - direction * pole.dot(direction)).normalized()
        along = (first * first - second * second + distance * distance) / (2 * distance)
        knee = hip + direction * along + bend * sqrt(max(0.0, first * first - along * along))
        ankle = hip + direction * distance
        ball = ankle - Quaternion(ACROSS, radians(sole)) @ (ankle_rest - ball_rest)

        def aim(bone, old, new):
            return old.rotation_difference(new) @ bone.bone.matrix_local.to_quaternion()

        upper_rotation = aim(upper, knee_rest - hip_rest, knee - hip)
        lower_rotation = aim(lower, ankle_rest - knee_rest, ankle - knee)
        foot_rotation = aim(foot, ball_rest - ankle_rest, ball - ankle)
        toe_rotation = Quaternion(ACROSS, radians(toes)) @ toe.bone.matrix_local.to_quaternion()
        self._set_world(upper, upper.parent.matrix.to_quaternion(), upper_rotation)
        self._set_world(lower, upper_rotation, lower_rotation)
        self._set_world(foot, lower_rotation, foot_rotation)
        self._set_world(toe, foot_rotation, toe_rotation)


def planted(sole=0.0, toes=0.0):
    return {key: (Vector(), sole, toes) for key in LIMBS}


def foot(phase, travel, duty, clearance, push, fold=12.0, lift_toes=30.0, heel=(0.70, 0.30)):
    """Ball offset, sole and toe pitch for one foot; contact at phase 0.

    `push` is the heel lift at toe-off; the swing fold starts from it, so
    nothing pops between stance and swing. The heel rises over the last
    `heel` = (start, span) of the stance.
    """
    back, up, stance, swing = gait.foot_track(phase, travel, duty, clearance)
    if stance is not None:
        rise = ease(max(0.0, stance - heel[0]) / heel[1])
        return Vector((0.0, back, 0.0)), push * rise, -14.0 * rise
    lift = sin(pi * swing)
    folding = (push + fold) * sin(pi * min(1.0, swing * 1.15)) + push * (1.0 - swing) ** 3
    toes = lift_toes * lift - 14.0 * max(0.0, 1.0 - swing * 4.0)
    return Vector((0.0, back, up)), folding * (1.0 - ease((swing - 0.8) / 0.2)), toes


def gait_feet(phase, frames, speed_mm, duty, offsets, clearance, foot_of):
    """Every foot's target for one gait phase; `foot_of(phase, travel, limb)` shapes one foot."""
    travel = gait.stance_travel(speed_mm / 1000, frames, FPS, duty)
    return {(limb, side): foot_of((phase - offsets[f"{limb}_{side}"]) % 1.0, travel, limb)
            for limb, side in LIMBS}


def bake(armature, rest, scale, frames, pose_frame, reference_hip, segments, keyed=None):
    """Sample every clip at 30 Hz into its own action and NLA strip.

    `pose_frame(pose, clip, index, frames)` poses one frame. `keyed`, when
    given, maps a clip to the only bones it keys (an upper-body action that a
    client layers over locomotion); otherwise every bone is keyed.
    """
    hip_height = (Vector(rest[f"{segments['hind'][0]}_l"][0]).z + Vector(rest[f"{segments['hind'][0]}_r"][0]).z) / 2
    clip_frames = frames(hip_height)
    state = armature.animation_data_create()
    pose = Pose(armature, rest, scale, hip_height, reference_hip, segments)
    for bone in pose.bones:
        bone.rotation_mode = "QUATERNION"
    for clip, frame_count in clip_frames.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        only = (keyed or {}).get(clip)
        for index in range(frame_count + 1):
            pose_frame(pose, clip, index, clip_frames)
            for bone in pose.bones:
                if bone.name != "root" and (only is None or bone.name in only):
                    bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
            if only is None or "pelvis" in only:
                pose.bones["pelvis"].keyframe_insert("location", frame=index + 1, group="pelvis")
        track = state.nla_tracks.new()
        track.name = clip
        strip = track.strips.new(clip, 1, action)
        strip.name = clip
        if strip.action_slot is None and strip.action_suitable_slots:
            strip.action_slot = strip.action_suitable_slots[0]
        state.action = None
    for bone in pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    state.use_nla = True
    bpy.context.view_layer.update()
