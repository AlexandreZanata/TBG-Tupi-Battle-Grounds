"""Idle, Walk and Attack for the `theropod_light_v1` rig, baked at 30 Hz (ART-006).

Body and tail use forward kinematics; legs use a digitigrade solve: the ball
of the foot is placed, the metatarsus is pitched about it, and a two-bone
solve reaches the ankle. Feet therefore stay planted while the pelvis moves.
Clip lengths, the walk reference speed and the bite contact frame are the
family constants that gameplay already uses (theropod_family.py).
"""

from math import cos, pi, radians, sin, sqrt, tau

import bpy
from mathutils import Quaternion, Vector

from generators.theropod_family import BITE_CONTACT_FRAME, CLIP_FRAMES, WALK_SPEED_MM_PER_S

FPS = 30
ACROSS = Vector((1.0, 0.0, 0.0))  # +rotation pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))
FORWARD = Vector((0.0, -1.0, 0.0))
WALK_DUTY = 0.56
TAIL = tuple(f"tail_{index:02}" for index in range(1, 7))

# Attack key poses: frame -> (drive, drop, thorax, neck, head, jaw, yaw, tail, reach).
# Distances are meters at 1.8 m; angles are degrees. Contact closes the jaw.
BITE = (
    (0, (0.00, 0.000, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0)),
    (3, (-0.07, -0.050, -6.0, -14.0, -8.0, 26.0, 0.0, -5.0, -6.0)),
    (5, (-0.04, -0.060, -4.0, -12.0, -10.0, 40.0, 0.0, -6.0, 4.0)),
    (6, (0.12, -0.065, 4.0, 10.0, 2.0, 38.0, 0.0, 3.0, 16.0)),
    (BITE_CONTACT_FRAME, (0.21, -0.060, 8.0, 18.0, 6.0, 1.0, 0.0, 6.0, 20.0)),
    (9, (0.19, -0.058, 7.0, 15.0, 4.0, 0.0, 5.0, 5.0, 16.0)),
    (11, (0.16, -0.052, 6.0, 12.0, 2.0, 0.0, -4.0, 3.0, 12.0)),
    (15, (0.08, -0.030, 2.5, 4.0, -1.0, 2.0, 1.0, -1.0, 4.0)),
    (19, (0.01, -0.006, -0.5, -1.0, 0.5, 1.5, 0.0, 0.5, -1.0)),
    (CLIP_FRAMES["Attack"], (0.00, 0.000, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0)),
)


def _ease(value):
    return value * value * (3.0 - 2.0 * value)


def _sample(keys, frame):
    for (first, a), (last, b) in zip(keys, keys[1:]):
        if frame <= last:
            blend = _ease((frame - first) / (last - first))
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return keys[-1][1]


class Pose:
    """Pose-bone helpers in armature space at one sampled frame."""

    def __init__(self, armature, rest, scale):
        self.bones = armature.pose.bones
        self.rest = rest
        self.scale = scale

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

    def leg(self, side, ball_offset, metatarsus, toes):
        """Plant the ball at rest + offset; pitch metatarsus and toes in degrees."""
        thigh, shin, foot, toe = (self.bones[f"{name}_{side}"] for name in ("thigh", "shin", "foot", "toe"))
        hip_rest, knee_rest = (Vector(point) for point in self.rest[thigh.name])
        ankle_rest, ball_rest = (Vector(point) for point in self.rest[foot.name])
        # Foot travel is gameplay ground speed, so offsets are not height-scaled.
        ball = ball_rest + ball_offset
        ankle = ball + Quaternion(ACROSS, radians(metatarsus)) @ (ankle_rest - ball_rest)
        hip = thigh.head.copy()
        upper, lower = (knee_rest - hip_rest).length, (ankle_rest - knee_rest).length
        reach = ankle - hip
        direction = reach.normalized()
        distance = min(upper + lower - 1e-4, max(abs(upper - lower) + 1e-4, reach.length))
        pole = knee_rest - hip_rest
        bend = (pole - direction * pole.dot(direction)).normalized()
        along = (upper * upper - lower * lower + distance * distance) / (2 * distance)
        knee = hip + direction * along + bend * sqrt(max(0.0, upper * upper - along * along))
        ankle = hip + direction * distance
        ball = ankle - Quaternion(ACROSS, radians(metatarsus)) @ (ankle_rest - ball_rest)

        def aim(bone, old, new):
            return old.rotation_difference(new) @ bone.bone.matrix_local.to_quaternion()

        thigh_rotation = aim(thigh, knee_rest - hip_rest, knee - hip)
        shin_rotation = aim(shin, ankle_rest - knee_rest, ankle - knee)
        foot_rotation = aim(foot, ball_rest - ankle_rest, ball - ankle)
        toe_rotation = Quaternion(ACROSS, radians(toes)) @ toe.bone.matrix_local.to_quaternion()
        self._set_world(thigh, thigh.parent.matrix.to_quaternion(), thigh_rotation)
        self._set_world(shin, thigh_rotation, shin_rotation)
        self._set_world(foot, shin_rotation, foot_rotation)
        self._set_world(toe, foot_rotation, toe_rotation)


def _tail_wave(pose, phase, yaw, pitch, lag):
    for index, name in enumerate(TAIL):
        weight = 0.55 + 0.12 * index
        pose.turn(name, UP, yaw * weight * sin(tau * phase - lag * index))
        pose.turn(name, ACROSS, pitch * weight * cos(tau * phase - lag * index))


def _idle(pose, phase):
    breath = sin(tau * phase)
    look = sin(tau * phase + 0.6)
    pose.move("pelvis", UP * (0.007 * breath) + ACROSS * (0.012 * sin(tau * phase - 0.4)))
    pose.turn("pelvis", FORWARD, 1.2 * sin(tau * phase - 0.4))
    pose.turn("spine_01", ACROSS, -1.0 * breath)
    pose.turn("spine_02", ACROSS, -1.4 * breath)
    pose.turn("neck_01", ACROSS, 1.2 * breath)
    pose.turn("neck_01", UP, 2.4 * look)
    pose.turn("neck_02", UP, 2.0 * look)
    pose.turn("head", UP, 4.0 * look)
    pose.turn("head", ACROSS, -1.5 * sin(2 * tau * phase))
    pose.turn("jaw", ACROSS, 2.0 + 1.5 * max(0.0, breath))
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, 2.0 * breath)
        pose.turn(f"hand_{side}", ACROSS, -3.0 * sign * sin(tau * phase + sign))
    _tail_wave(pose, phase, 2.2, 0.6, 0.55)
    return {"l": (Vector(), 0.0, 0.0), "r": (Vector(), 0.0, 0.0)}


def _foot_plan(phase, stride):
    """Ball offset and metatarsus/toe pitch for one foot; contact at phase 0."""
    if phase < WALK_DUTY:
        progress = phase / WALK_DUTY
        y = stride * (progress - 0.5)
        heel = _ease(max(0.0, progress - 0.72) / 0.28)
        return Vector((0.0, y, 0.0)), 24.0 * heel, -16.0 * heel
    swing = (phase - WALK_DUTY) / (1.0 - WALK_DUTY)
    travel = _ease(swing)
    y = stride * (0.5 - travel)
    lift = sin(pi * swing)
    height = 0.13 * lift ** 1.2
    fold = 44.0 * sin(pi * min(1.0, swing * 1.15)) + 24.0 * (1.0 - swing) ** 3
    curl = 38.0 * lift - 10.0 * max(0.0, 1.0 - swing * 4.0)
    return Vector((0.0, y, height)), fold * (1.0 - _ease(max(0.0, swing - 0.8) / 0.2)), curl


def _walk(pose, phase):
    beat = tau * phase
    stride = WALK_SPEED_MM_PER_S / 1000.0 * CLIP_FRAMES["Walk"] / FPS * WALK_DUTY
    bob = 0.016 * cos(2 * beat - 2 * tau * 0.27) - 0.014
    pose.move("pelvis", UP * bob + ACROSS * (0.020 * sin(beat)))
    pose.turn("pelvis", UP, 4.0 * sin(beat + 0.4))
    pose.turn("pelvis", FORWARD, 2.6 * sin(beat))
    pose.turn("spine_01", UP, -2.0 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.6 * sin(beat + 0.6))
    pose.turn("spine_02", FORWARD, -1.8 * sin(beat))
    # The neck and head counter the body so the gaze stays steady.
    pose.turn("neck_01", UP, -1.5 * sin(beat + 0.8))
    pose.turn("neck_01", ACROSS, 2.0 * cos(2 * beat - 2 * tau * 0.27))
    pose.turn("head", ACROSS, -2.4 * cos(2 * beat - 2 * tau * 0.27))
    pose.turn("head", UP, -1.2 * sin(beat + 1.0))
    pose.turn("jaw", ACROSS, 2.5)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, 5.0 * sign * sin(beat + 0.3))
        pose.turn(f"forearm_{side}", ACROSS, 3.0 * sign * sin(beat + 0.7))
    _tail_wave(pose, phase, -3.4, 0.9, 0.42)
    return {"l": _foot_plan(phase, stride), "r": _foot_plan((phase + 0.5) % 1.0, stride)}


def _attack(pose, frame):
    drive, drop, thorax, neck, head, jaw, yaw, tail, reach = _sample(BITE, frame)
    pose.move("pelvis", FORWARD * drive + UP * drop)
    pose.turn("spine_01", ACROSS, thorax * 0.35)
    pose.turn("spine_02", ACROSS, thorax * 0.65)
    pose.turn("neck_01", ACROSS, neck * 0.55)
    pose.turn("neck_02", ACROSS, neck * 0.45)
    pose.turn("head", ACROSS, head)
    pose.turn("head", UP, yaw)
    pose.turn("neck_02", UP, yaw * 0.5)
    pose.turn("jaw", ACROSS, jaw)
    for side in ("l", "r"):
        pose.turn(f"arm_{side}", ACROSS, -reach)
        pose.turn(f"forearm_{side}", ACROSS, -reach * 0.5)
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, -tail * (1.0 - index * 0.12))
        pose.turn(name, UP, -yaw * 0.6 * (index + 1) / 6)
    # Feet stay planted; the trailing foot rolls onto its ball under the lunge.
    roll = 14.0 * max(0.0, drive) / 0.21
    return {"l": (Vector(), roll, -roll * 0.6), "r": (Vector(), roll * 0.6, -roll * 0.4)}


def _pose(pose, clip, index):
    for bone in pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    phase = index % CLIP_FRAMES[clip] / CLIP_FRAMES[clip]
    if clip == "Idle":
        feet = _idle(pose, phase)
    elif clip == "Walk":
        feet = _walk(pose, phase)
    else:
        feet = _attack(pose, index)
    bpy.context.view_layer.update()
    for side in ("l", "r"):
        offset, metatarsus, toes = feet[side]
        pose.leg(side, offset, metatarsus, toes)


def bake(armature, rest, scale):
    """Sample every clip at 30 Hz into its own action and NLA strip."""
    state = armature.animation_data_create()
    pose = Pose(armature, rest, scale)
    for bone in pose.bones:
        bone.rotation_mode = "QUATERNION"
    for clip, frame_count in CLIP_FRAMES.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        for index in range(frame_count + 1):
            _pose(pose, clip, index)
            for bone in pose.bones:
                if bone.name != "root":
                    bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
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
