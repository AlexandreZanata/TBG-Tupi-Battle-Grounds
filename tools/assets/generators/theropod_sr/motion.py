"""Clip library for the `theropod_light_v1` rig, baked at 30 Hz (ART-006, SR12).

Body and tail use forward kinematics; legs use a digitigrade solve: the ball
of the foot is placed, the metatarsus is pitched about it, and a two-bone
solve reaches the ankle. Feet therefore stay planted while the pelvis moves.

Idle, Attack and the bite contact frame keep the family timing gameplay uses
(theropod_family.py). Walk and Run cycles come from the built skeleton's hip
height through `generators.gait`: the reference 1.8 m raptor walks its
authored 30 frames, and any other size gets a dynamically similar cycle
whose stance feet never slide at the registry locomotion speeds. Clearances,
bob and crouch scale with the hip height too.
"""

from math import cos, pi, radians, sin, sqrt, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.theropod_family import (ATTACK_LOW_CONTACT_FRAME, ATTACK_LOW_FRAMES, BITE_CONTACT_FRAME, CLIP_FRAMES,
                                        RUN_SPEED_MM_PER_S, UPPER_BODY, WALK_SPEED_MM_PER_S)

FPS = 30
ACROSS = Vector((1.0, 0.0, 0.0))  # +rotation pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))
FORWARD = Vector((0.0, -1.0, 0.0))
WALK_DUTY = 0.56
# A grounded bird run: each foot is down for 42% of the cycle, so both feet
# leave the ground briefly twice per cycle.
RUN_DUTY = 0.42
# Hip height of the built 1.8 m reference raptor; gait offsets scale from it.
REFERENCE_HIP_M = 1.104
HIT_FRAMES = 11
DEATH_FRAMES = 39
DEATH_SETTLED = 33
# Positive roll about the forward axis lifts the left flank: the body ends on its right side.
DEATH_ROLL_DEG = 80.0
TAIL = tuple(f"tail_{index:02}" for index in range(1, 7))
DEATH_TAIL_YAW = (16.0, -14.0, 1.0, 1.0, 1.0, 1.0)

# Bites key only the upper body (UPPER_BODY): the legs, pelvis and tail keep
# whatever locomotion plays under them. Key poses: frame -> (lean, neck,
# arch, head, jaw, yaw, reach). `lean` pitches the two spine joints, `neck`
# the neck base and `arch` the upper neck; angles are degrees, positive
# pitches a forward-pointing bone down.
# Mid-height bite: the jaw closes about 1.6 m ahead of the hips, 0.95 m up.
BITE = (
    (0, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
    (3, (-4.0, -14.0, -6.0, -8.0, 26.0, 0.0, -6.0)),
    (5, (-2.0, -10.0, -4.0, -10.0, 40.0, 0.0, 4.0)),
    (6, (3.0, 14.0, -1.0, -8.0, 38.0, 0.0, 16.0)),
    (BITE_CONTACT_FRAME, (6.0, 32.0, -2.0, -16.0, 1.0, 0.0, 20.0)),
    (9, (5.5, 29.0, -2.0, -14.0, 0.0, 5.0, 16.0)),
    (11, (4.5, 23.0, -1.5, -11.0, 0.0, -4.0, 12.0)),
    (15, (2.0, 9.0, -0.5, -4.0, 2.0, 1.0, 4.0)),
    (19, (0.3, 1.0, 0.0, -0.5, 1.5, 0.0, -1.0)),
    (CLIP_FRAMES["Attack"], (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
)
# Low bite for small prey: the jaw closes about 1.41 m ahead of the hips and
# 0.5 m above the ground, the neck reaching forward and down (a short lunge).
BITE_LOW = (
    (0, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
    (4, (-3.0, -10.0, -6.0, -6.0, 22.0, 0.0, -6.0)),
    (7, (6.0, 28.0, 3.0, -2.0, 44.0, 0.0, 10.0)),
    (ATTACK_LOW_CONTACT_FRAME, (10.0, 46.0, 6.0, -6.0, 1.0, 0.0, 18.0)),
    (11, (9.5, 43.0, 5.5, -5.0, 0.0, 4.0, 16.0)),
    (14, (6.0, 28.0, 3.5, -3.0, 2.0, -3.0, 9.0)),
    (18, (1.5, 6.0, 1.0, -0.5, 1.5, 0.0, 1.0)),
    (ATTACK_LOW_FRAMES, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
)
# Clips that key only UPPER_BODY.
LAYERED = {"Attack": UPPER_BODY, "AttackLow": UPPER_BODY}


def clip_frames(hip_height):
    """Frame count of every clip for a skeleton whose hip stands `hip_height` m high."""
    return {
        "Idle": CLIP_FRAMES["Idle"],
        "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Attack": CLIP_FRAMES["Attack"],
        "AttackLow": ATTACK_LOW_FRAMES,
        "Hit": HIT_FRAMES,
        "Death": DEATH_FRAMES,
    }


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

    def nudge(self, name, vector):
        """Add an armature-space offset to whatever `move` already set."""
        bone = self.bones[name]
        bone.location = bone.location + bone.bone.matrix_local.to_quaternion().inverted() @ (vector * self.scale)

    def _set_world(self, bone, parent_rotation, wanted):
        rest = bone.parent.bone.matrix_local.to_quaternion().inverted() @ bone.bone.matrix_local.to_quaternion()
        bone.rotation_quaternion = (parent_rotation @ rest).inverted() @ wanted

    def ball_rest(self, side):
        return Vector(self.rest[f"foot_{side}"][1])

    def hip(self, side):
        return self.bones[f"thigh_{side}"].head.copy()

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


def _planted():
    return {"l": (Vector(), 0.0, 0.0), "r": (Vector(), 0.0, 0.0)}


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
    return _planted()


def _foot(phase, travel, duty, clearance, push, curl):
    """Ball offset and metatarsus/toe pitch for one foot; contact at phase 0.

    `push` is the heel lift at toe-off and the start of the swing fold; the
    swing toe curl starts where the stance push-off left it, so nothing pops.
    """
    back, up, stance, swing = gait.foot_track(phase, travel, duty, clearance)
    if stance is not None:
        heel = _ease(max(0.0, stance - 0.72) / 0.28)
        return Vector((0.0, back, 0.0)), push * heel, -16.0 * heel
    lift = sin(pi * swing)
    fold = (push + 20.0) * sin(pi * min(1.0, swing * 1.15)) + push * (1.0 - swing) ** 3
    toes = curl * lift - 16.0 * max(0.0, 1.0 - swing * 4.0)
    return Vector((0.0, back, up)), fold * (1.0 - _ease((swing - 0.8) / 0.2)), toes


def _walk(pose, phase, frames):
    beat = tau * phase
    travel = gait.stance_travel(WALK_SPEED_MM_PER_S / 1000, frames, FPS, WALK_DUTY)
    bob = (0.016 * cos(2 * beat - 2 * tau * 0.27) - 0.014) * pose.size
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
    clearance = 0.13 * pose.size
    return {"l": _foot(phase, travel, WALK_DUTY, clearance, 24.0, 38.0),
            "r": _foot((phase + 0.5) % 1.0, travel, WALK_DUTY, clearance, 24.0, 38.0)}


def _run(pose, phase, frames):
    """A ground-running bird: crouched, pitched forward, head steady, tail level."""
    beat = tau * phase
    travel = gait.stance_travel(RUN_SPEED_MM_PER_S / 1000, frames, FPS, RUN_DUTY)
    # Lowest at each mid-stance (compression), highest in the short flight.
    bounce = cos(2 * beat - 2 * tau * RUN_DUTY / 2)
    pose.move("pelvis", UP * ((-0.030 * bounce - 0.060) * pose.size) + ACROSS * (0.014 * sin(beat))
              + FORWARD * (0.03 * pose.size))
    pose.turn("pelvis", ACROSS, 5.0 + 1.5 * bounce)
    pose.turn("pelvis", UP, 5.5 * sin(beat + 0.35))
    pose.turn("pelvis", FORWARD, 3.0 * sin(beat))
    pose.turn("spine_01", UP, -2.8 * sin(beat + 0.35))
    pose.turn("spine_02", UP, -2.2 * sin(beat + 0.55))
    pose.turn("spine_02", FORWARD, -2.4 * sin(beat))
    # Neck reaches forward; head pitches back so the eyes stay level.
    pose.turn("neck_01", ACROSS, 6.0 + 2.6 * bounce)
    pose.turn("neck_02", ACROSS, 3.0)
    pose.turn("neck_01", UP, -2.0 * sin(beat + 0.8))
    pose.turn("head", ACROSS, -12.0 - 4.0 * bounce)
    pose.turn("head", UP, -1.8 * sin(beat + 1.0))
    pose.turn("jaw", ACROSS, 7.0 + 2.0 * max(0.0, bounce))
    for side, sign in (("l", 1), ("r", -1)):
        # Arms tucked against the chest, pumping slightly against the legs.
        pose.turn(f"arm_{side}", ACROSS, -14.0 + 7.0 * sign * sin(beat + 0.3))
        pose.turn(f"forearm_{side}", ACROSS, -22.0 + 5.0 * sign * sin(beat + 0.7))
        pose.turn(f"hand_{side}", ACROSS, -10.0)
    # The tail counters the pelvis yaw and stays near level against the body pitch.
    for index, name in enumerate(TAIL):
        weight = 0.5 + 0.14 * index
        pose.turn(name, UP, -5.0 * weight * sin(beat - 0.40 * index))
        pose.turn(name, ACROSS, -1.6 + 1.6 * weight * cos(2 * beat - 2 * tau * RUN_DUTY / 2 - 0.5 * index))
    clearance = 0.20 * pose.size
    return {"l": _foot(phase, travel, RUN_DUTY, clearance, 40.0, 46.0),
            "r": _foot((phase + 0.5) % 1.0, travel, RUN_DUTY, clearance, 40.0, 46.0)}


def _bite(pose, keys, frame):
    """Upper-body bite: spine lean, neck reach, head aim and jaw; legs untouched."""
    lean, neck, arch, head, jaw, yaw, reach = _sample(keys, frame)
    pose.turn("spine_01", ACROSS, lean * 0.40)
    pose.turn("spine_02", ACROSS, lean * 0.60)
    pose.turn("neck_01", ACROSS, neck)
    pose.turn("neck_02", ACROSS, arch)
    pose.turn("head", ACROSS, head)
    pose.turn("head", UP, yaw)
    pose.turn("neck_02", UP, yaw * 0.5)
    pose.turn("jaw", ACROSS, jaw)
    for side in ("l", "r"):
        pose.turn(f"arm_{side}", ACROSS, -reach)
        pose.turn(f"forearm_{side}", ACROSS, -reach * 0.5)
    return _planted()


def _hit(pose, frame):
    """A struck flinch that starts and ends on the Idle start pose."""
    _idle(pose, 0.0)
    jolt = _ease(frame / 2.0) * (1.0 - _ease((frame - 2.0) / (HIT_FRAMES - 2.0)))
    pose.nudge("pelvis", (-FORWARD * 0.07 - UP * 0.035) * jolt)
    pose.turn("pelvis", ACROSS, -3.0 * jolt)
    pose.turn("spine_01", ACROSS, -4.0 * jolt)
    pose.turn("spine_02", ACROSS, -5.0 * jolt)
    pose.turn("spine_02", UP, 3.0 * jolt)
    pose.turn("neck_01", ACROSS, -9.0 * jolt)
    pose.turn("neck_02", UP, 7.0 * jolt)
    pose.turn("head", UP, 10.0 * jolt)
    pose.turn("head", ACROSS, -6.0 * jolt)
    pose.turn("jaw", ACROSS, 20.0 * jolt)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, -16.0 * jolt)
        pose.turn(f"forearm_{side}", UP, 6.0 * sign * jolt)
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, 4.0 * jolt * (1.0 - 0.1 * index))
    # Weight shifts back: each foot rolls slightly onto its ball.
    return {side: (Vector(), 6.0 * jolt, -4.0 * jolt) for side in ("l", "r")}


def _death_body(pose, frame):
    """Buckle, then roll onto the right side and settle; returns the roll progress."""
    buckle = _ease(frame / 12.0)
    roll = _ease((frame - 9.0) / (DEATH_SETTLED - 9.0))
    slump = _ease((frame - 18.0) / (DEATH_SETTLED - 18.0))
    # Knees fold first (pelvis to about 0.5 m), then the body falls onto its flank.
    drop = (1.12 - 0.50) * buckle + (0.50 - 0.27) * roll
    pose.move("pelvis", UP * -drop + ACROSS * (-0.16 * roll) + FORWARD * (0.05 * buckle))
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("pelvis", ACROSS, 3.0 * buckle - 3.0 * roll)
    pose.turn("spine_01", ACROSS, 4.0 * buckle)
    pose.turn("spine_02", ACROSS, 5.0 * buckle - 3.0 * slump)
    # The neck and head fall toward the ground, the animal's right once rolled.
    pose.turn("neck_01", ACROSS, 22.0 * buckle - 14.0 * slump)
    pose.turn("neck_02", ACROSS, 10.0 * buckle - 8.0 * slump)
    pose.turn("neck_01", UP, -9.0 * slump)
    pose.turn("neck_02", UP, -7.0 * slump)
    pose.turn("head", UP, -3.0 * slump)
    pose.turn("head", ACROSS, 6.0 * buckle - 4.0 * slump)
    pose.turn("jaw", ACROSS, 6.0 + 16.0 * buckle - 8.0 * slump)
    for side in ("l", "r"):
        pose.turn(f"arm_{side}", ACROSS, 24.0 * buckle)
        pose.turn(f"forearm_{side}", ACROSS, 18.0 * buckle)
        pose.turn(f"hand_{side}", ACROSS, 20.0 * buckle)
    # The tail sags as the hips drop; once rolled, its root bends to the
    # ground and the rest lies along it, thinning toward the tip.
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, -3.5 * buckle + 2.5 * slump)
        pose.turn(name, UP, DEATH_TAIL_YAW[index] * slump)
    return roll


def _death_feet(pose, roll):
    """Feet stay planted while the knees fold, then follow the body to rest.

    The lower (right) leg stretches forward along the ground so its knee
    cannot dig in; the upper leg folds and rests on it.
    """
    feet = {}
    turn = Quaternion(FORWARD, radians(DEATH_ROLL_DEG))
    lying = {"r": (Vector((0.0, -0.50, -0.80)), 0.10), "l": (Vector((0.0, -0.30, -0.66)), 0.17)}
    for side, (reach, rest_height) in lying.items():
        resting = pose.hip(side) + turn @ (reach * pose.size) - pose.ball_rest(side)
        resting.z = rest_height * pose.size - pose.ball_rest(side).z
        feet[side] = (Vector().lerp(resting, roll), 30.0 * roll, 10.0 * roll)
    return feet


def _pose(pose, clip, index, frames):
    for bone in pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    phase = index % frames[clip] / frames[clip]
    roll = None
    if clip == "Idle":
        feet = _idle(pose, phase)
    elif clip == "Walk":
        feet = _walk(pose, phase, frames["Walk"])
    elif clip == "Run":
        feet = _run(pose, phase, frames["Run"])
    elif clip == "Hit":
        feet = _hit(pose, index)
    elif clip == "Death":
        roll = _death_body(pose, min(index, DEATH_SETTLED))
        feet = None
    elif clip == "AttackLow":
        feet = _bite(pose, BITE_LOW, index)
    else:
        feet = _bite(pose, BITE, index)
    bpy.context.view_layer.update()
    if feet is None:
        feet = _death_feet(pose, roll)
    for side in ("l", "r"):
        offset, metatarsus, toes = feet[side]
        pose.leg(side, offset, metatarsus, toes)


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
        only = LAYERED.get(clip)
        for index in range(frame_count + 1):
            _pose(pose, clip, index, frames)
            for bone in pose.bones:
                if bone.name != "root" and (only is None or bone.name in only):
                    bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
            if only is None:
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
