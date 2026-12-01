"""Capybara clip library for the `rodent_quadruped_v1` rig, baked at 30 Hz (SR12).

Each leg is a two-bone solve to a planted ball of the foot (hind) or palm
(fore), with the sole pitched about that ball, so feet stay still while the
body moves. Walk is a lateral-sequence walk, Run a bounding gallop (hind
pair, then fore pair). Cycle lengths come from the built hind hip height
through `generators.gait`, so stance feet never slide at the registry
locomotion speeds. The Attack bite closes at `BITE_CONTACT_FRAME`.
"""

from math import cos, pi, radians, sin, sqrt, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.capybara_family import RUN_SPEED_MM_PER_S, SEGMENTS as NAMES, WALK_SPEED_MM_PER_S

FPS = 30
ACROSS = Vector((1.0, 0.0, 0.0))  # +rotation pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))
FORWARD = Vector((0.0, -1.0, 0.0))
WALK_DUTY = 0.68
RUN_DUTY = 0.38
# Footfall phase of each limb: lateral-sequence walk and bounding gallop.
WALK_PHASE = {"hind_l": 0.0, "fore_l": 0.25, "hind_r": 0.5, "fore_r": 0.75}
RUN_PHASE = {"hind_l": 0.0, "hind_r": 0.07, "fore_l": 0.50, "fore_r": 0.57}
CLIP_SECONDS = {"Idle": 3.0, "Graze": 2.0, "Attack": 0.6, "Hit": 0.3, "Death": 1.2}
BITE_CONTACT_FRAME = 8
DEATH_SETTLED = 30
DEATH_ROLL_DEG = 82.0
REFERENCE_HIP_M = 0.36

# Bite key poses: frame -> (drive, rise, neck, head, jaw, ears). Meters and degrees.
BITE = (
    (0, (0.00, 0.000, 0.0, 0.0, 2.0, 0.0)),
    (3, (-0.04, -0.010, -6.0, -4.0, 10.0, -20.0)),
    (6, (0.035, -0.008, 4.0, -6.0, 30.0, -30.0)),
    (BITE_CONTACT_FRAME, (0.07, -0.012, 7.0, 2.0, 1.0, -30.0)),
    (11, (0.055, -0.008, 4.0, 1.0, 4.0, -24.0)),
    (15, (0.015, -0.002, 0.0, 0.0, 2.0, -6.0)),
    (18, (0.00, 0.000, 0.0, 0.0, 2.0, 0.0)),
)


def clip_frames(hip_height):
    frames = {"Idle": round(CLIP_SECONDS["Idle"] * FPS), "Graze": round(CLIP_SECONDS["Graze"] * FPS),
              "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
              "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS)}
    for clip in ("Attack", "Hit", "Death"):
        frames[clip] = round(CLIP_SECONDS[clip] * FPS)
    return frames


def _ease(value):
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


def _sample(keys, frame):
    for (first, a), (last, b) in zip(keys, keys[1:]):
        if frame <= last:
            blend = _ease((frame - first) / (last - first))
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return keys[-1][1]


class Pose:
    """Pose-bone helpers in armature space at one sampled frame."""

    def __init__(self, armature, rest, scale, hip_height):
        self.bones = armature.pose.bones
        self.rest = rest
        self.scale = scale
        self.size = hip_height / REFERENCE_HIP_M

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
        return Vector(self.rest[f"{NAMES[limb][2]}_{side}"][1])

    def hip(self, limb, side):
        return self.bones[f"{NAMES[limb][0]}_{side}"].head.copy()

    def leg(self, limb, side, ball_offset, sole, toes):
        """Plant the ball at rest + offset; pitch the sole and toes in degrees."""
        upper, lower, foot, toe = (self.bones[f"{name}_{side}"] for name in NAMES[limb])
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


LIMBS = tuple((limb, side) for limb in ("hind", "fore") for side in ("l", "r"))


def _planted(sole=0.0, toes=0.0):
    return {key: (Vector(), sole, toes) for key in LIMBS}


def _foot(phase, travel, duty, clearance, limb):
    """Ball offset, sole and toe pitch for one foot; contact at phase 0."""
    back, up, stance, swing = gait.foot_track(phase, travel, duty, clearance)
    push = 18.0 if limb == "hind" else 16.0
    if stance is not None:
        heel = _ease(max(0.0, stance - 0.70) / 0.30)
        return Vector((0.0, back, 0.0)), push * heel, -14.0 * heel
    lift = sin(pi * swing)
    fold = (push + 12.0) * sin(pi * min(1.0, swing * 1.15)) + push * (1.0 - swing) ** 3
    toes = 30.0 * lift - 14.0 * max(0.0, 1.0 - swing * 4.0)
    return Vector((0.0, back, up)), fold * (1.0 - _ease((swing - 0.8) / 0.2)), toes


def _ears(pose, back, flick_l=0.0, flick_r=0.0):
    pose.turn("ear_l", ACROSS, back + flick_l)
    pose.turn("ear_r", ACROSS, back + flick_r)


def _idle(pose, phase, frames):
    breath = sin(tau * phase * 2)
    look = sin(tau * phase + 0.8)
    pose.move("pelvis", UP * (0.003 * breath))
    pose.turn("spine_01", ACROSS, -0.8 * breath)
    pose.turn("spine_02", ACROSS, 0.6 * breath)
    pose.turn("neck", UP, 5.0 * look)
    pose.turn("neck", ACROSS, 1.5 * sin(tau * phase))
    pose.turn("head", UP, 4.0 * look)
    pose.turn("head", ACROSS, -1.0 * sin(tau * phase * 2 + 0.4))
    pose.turn("jaw", ACROSS, 1.5 + 1.5 * max(0.0, sin(tau * phase * 6)))
    index = phase * frames

    def twitch(at):
        return 22.0 * max(0.0, 1.0 - abs(index - at) / 3.0)

    _ears(pose, 0.0, -twitch(24) - twitch(30), -twitch(62))
    return _planted()


def _graze(pose, phase):
    chew = sin(tau * phase * 4)
    sway = sin(tau * phase)
    pose.move("pelvis", UP * -0.008 + FORWARD * 0.01)
    pose.turn("spine_02", ACROSS, 7.0)
    pose.turn("neck", ACROSS, 31.0 + 2.0 * sway)
    pose.turn("neck", UP, 6.0 * sway)
    pose.turn("head", ACROSS, 22.0 + 2.0 * chew)
    pose.turn("head", UP, 3.0 * sin(tau * phase * 2))
    pose.turn("jaw", ACROSS, 5.0 + 5.0 * max(0.0, chew))
    _ears(pose, -8.0, 6.0 * max(0.0, sin(tau * phase * 3)), 0.0)
    return _planted()


def _gait(pose, phase, frames, speed_mm, duty, offsets, clearance):
    travel = gait.stance_travel(speed_mm / 1000, frames, FPS, duty)
    return {(limb, side): _foot((phase - offsets[f"{limb}_{side}"]) % 1.0, travel, duty, clearance, limb)
            for limb, side in LIMBS}


def _walk(pose, phase, frames):
    beat = tau * phase
    pose.move("pelvis", UP * ((0.007 * cos(2 * beat) - 0.006) * pose.size) + ACROSS * (0.008 * sin(beat)))
    pose.turn("pelvis", FORWARD, 2.0 * sin(beat))
    pose.turn("pelvis", UP, 2.5 * sin(beat + 0.3))
    pose.turn("spine_01", UP, -1.8 * sin(beat + 0.5))
    pose.turn("spine_02", FORWARD, -1.6 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.5 * sin(beat + 0.9))
    pose.turn("neck", ACROSS, 3.0 + 2.0 * cos(2 * beat - 1.6))
    pose.turn("head", ACROSS, -1.5 * cos(2 * beat - 1.6))
    pose.turn("neck", UP, -1.5 * sin(beat + 1.2))
    pose.turn("jaw", ACROSS, 2.0)
    _ears(pose, -4.0)
    return _gait(pose, phase, frames, WALK_SPEED_MM_PER_S, WALK_DUTY, WALK_PHASE, 0.065 * pose.size)


def _run(pose, phase, frames):
    """A bounding gallop: the back flexes as the hind feet land and extends at fore push-off."""
    beat = tau * phase
    flex = sin(beat - 0.6)
    pose.move("pelvis", UP * ((0.028 * sin(beat + 0.9) - 0.018) * pose.size) + FORWARD * (0.012 * pose.size))
    pose.turn("pelvis", ACROSS, -7.0 * flex)
    pose.turn("spine_01", ACROSS, 5.5 * flex)
    pose.turn("spine_02", ACROSS, 4.0 * flex)
    pose.turn("pelvis", UP, 1.5 * sin(beat))
    pose.turn("neck", ACROSS, -6.0 - 4.0 * flex)
    pose.turn("head", ACROSS, 2.0 + 3.0 * flex)
    pose.turn("jaw", ACROSS, 4.0)
    _ears(pose, -26.0)
    return _gait(pose, phase, frames, RUN_SPEED_MM_PER_S, RUN_DUTY, RUN_PHASE, 0.075 * pose.size)


def _attack(pose, frame):
    drive, rise, neck, head, jaw, ears = _sample(BITE, frame)
    pose.move("pelvis", FORWARD * drive + UP * rise)
    pose.turn("spine_01", ACROSS, -2.0 * drive / 0.07)
    pose.turn("spine_02", ACROSS, -3.0 * drive / 0.07)
    pose.turn("neck", ACROSS, neck)
    pose.turn("head", ACROSS, head)
    pose.turn("jaw", ACROSS, jaw)
    _ears(pose, ears)
    roll = 16.0 * max(0.0, drive) / 0.07
    feet = _planted()
    for side in ("l", "r"):
        feet[("hind", side)] = (Vector(), roll, -roll * 0.6)
    return feet


def _hit(pose, frame, frames):
    jolt = _ease(frame / 2.0) * (1.0 - _ease((frame - 2.0) / (frames - 2.0)))
    pose.move("pelvis", (-FORWARD * 0.04 - UP * 0.02) * jolt)
    pose.turn("spine_02", ACROSS, -5.0 * jolt)
    pose.turn("neck", ACROSS, -12.0 * jolt)
    pose.turn("neck", UP, 9.0 * jolt)
    pose.turn("head", UP, 8.0 * jolt)
    pose.turn("jaw", ACROSS, 14.0 * jolt)
    _ears(pose, -30.0 * jolt)
    return _planted()


def _death_body(pose, frame):
    buckle = _ease(frame / 10.0)
    roll = _ease((frame - 7.0) / (DEATH_SETTLED - 7.0))
    slump = _ease((frame - 15.0) / (DEATH_SETTLED - 15.0))
    pose.move("pelvis", UP * -(0.14 * buckle + 0.09 * roll) + ACROSS * (-0.08 * roll))
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("spine_02", ACROSS, 6.0 * buckle - 4.0 * slump)
    pose.turn("neck", ACROSS, 18.0 * buckle - 12.0 * slump)
    pose.turn("neck", UP, -12.0 * slump)
    pose.turn("head", UP, -6.0 * slump)
    pose.turn("head", ACROSS, 8.0 * buckle - 6.0 * slump)
    pose.turn("jaw", ACROSS, 4.0 + 10.0 * buckle)
    _ears(pose, -20.0 * buckle)
    return roll


def _death_feet(pose, roll):
    """Feet stay planted while the legs fold, then lie out from the body."""
    turn = Quaternion(FORWARD, radians(DEATH_ROLL_DEG))
    feet = {}
    for limb, side in LIMBS:
        lower = side == "r"
        reach = Vector((0.0, -0.10 if limb == "hind" else -0.06, -0.30)) * pose.size
        resting = pose.hip(limb, side) + turn @ reach - pose.ball_rest(limb, side)
        resting.z = (0.03 if lower else 0.09) * pose.size - pose.ball_rest(limb, side).z
        feet[(limb, side)] = (Vector().lerp(resting, roll), 20.0 * roll, 10.0 * roll)
    return feet


def _pose(pose, clip, index, frames):
    for bone in pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    count = frames[clip]
    phase = index % count / count
    roll = None
    if clip == "Idle":
        feet = _idle(pose, phase, count)
    elif clip == "Graze":
        feet = _graze(pose, phase)
    elif clip == "Walk":
        feet = _walk(pose, phase, count)
    elif clip == "Run":
        feet = _run(pose, phase, count)
    elif clip == "Attack":
        feet = _attack(pose, index)
    elif clip == "Hit":
        feet = _hit(pose, index, count)
    else:
        roll = _death_body(pose, min(index, DEATH_SETTLED))
        feet = None
    bpy.context.view_layer.update()
    if feet is None:
        feet = _death_feet(pose, roll)
    for limb, side in LIMBS:
        offset, sole, toes = feet[(limb, side)]
        pose.leg(limb, side, offset, sole, toes)


def bake(armature, rest, scale):
    """Sample every clip at 30 Hz into its own action and NLA strip."""
    hip_height = (Vector(rest["thigh_l"][0]).z + Vector(rest["thigh_r"][0]).z) / 2
    frames = clip_frames(hip_height)
    state = armature.animation_data_create()
    pose = Pose(armature, rest, scale, hip_height)
    for bone in pose.bones:
        bone.rotation_mode = "QUATERNION"
    for clip, frame_count in frames.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        for index in range(frame_count + 1):
            _pose(pose, clip, index, frames)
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
