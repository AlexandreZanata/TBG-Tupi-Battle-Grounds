"""Clip library for `irritator_spinosaur_v1`, baked at 30 Hz.

Eight agile semi-aquatic predator clips:
- `Idle`: sinuous river-stalker breathing, slow water-scanning snout sweep, tail sway
- `Walk` (1500 mm/s) & `Run` (3400 mm/s): non-sliding digitigrade gait via `generators.gait`
- `Windup`: coiled riverbank ambush crouch with jaws hissed open & fishing claws raised
- `Attack`: signature snapping crocodile bite + twin slashing hooked fishing-arm swipe
- `AttackLow`: swift downward riverside snap for low targets
- `Hit` & `Death`: responsive predatory recoil and dramatic collapse onto flank
"""

from math import cos, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.irritator_family import (
    ATTACK_LOW_CONTACT_FRAME,
    ATTACK_LOW_FRAMES,
    BITE_SLASH_CONTACT_FRAME,
    CLIP_FRAMES,
    RUN_SPEED_MM_PER_S,
    UPPER_BODY,
    WALK_SPEED_MM_PER_S,
    WINDUP_FRAMES,
)
from generators.theropod_sr.motion import (
    ACROSS,
    DEATH_FRAMES,
    DEATH_ROLL_DEG,
    DEATH_SETTLED,
    DEATH_TAIL_YAW,
    FORWARD,
    FPS,
    HIT_FRAMES,
    Pose,
    TAIL,
    UP,
    _death_feet,
    _ease,
    _foot,
    _planted,
    _sample,
    _tail_wave,
)

WALK_DUTY = 0.56
RUN_DUTY = 0.42
LAYERED = {"Attack": UPPER_BODY, "AttackLow": UPPER_BODY}

# Signature Spinosaurid Crocodile Snap + Hooked Fishing-Claw Slash (`Attack`, contact frame 8):
# (lean, neck, arch, head, jaw, yaw, arm_slash_pitch)
SNAP_SLASH = (
    (0, (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
    (3, (-4.0, -14.0, -10.0, 12.0, 28.0, -8.0, -34.0)),
    (5, (2.0, -4.0, -8.0, 4.0, 46.0, -4.0, -42.0)),
    (BITE_SLASH_CONTACT_FRAME, (9.0, 22.0, 6.0, -12.0, 2.0, 10.0, 38.0)),
    (11, (7.0, 18.0, 4.0, -8.0, 4.0, -6.0, 26.0)),
    (16, (3.0, 6.0, 2.0, -3.0, 3.0, 0.0, 10.0)),
    (CLIP_FRAMES["Attack"], (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
)

# Swift downward riverside snap (`AttackLow`, contact frame 9).
RIVER_SNAP_LOW = (
    (0, (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
    (4, (-3.0, -10.0, -6.0, 4.0, 32.0, 0.0, -20.0)),
    (7, (7.0, 28.0, 8.0, -2.0, 48.0, 0.0, 16.0)),
    (ATTACK_LOW_CONTACT_FRAME, (12.0, 44.0, 10.0, -8.0, 1.0, 6.0, 32.0)),
    (13, (8.0, 32.0, 6.0, -4.0, 2.0, -5.0, 20.0)),
    (17, (3.0, 12.0, 2.0, -2.0, 2.0, 0.0, 8.0)),
    (ATTACK_LOW_FRAMES, (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
)


def clip_frames(hip_height):
    return {
        "Idle": CLIP_FRAMES["Idle"],
        "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Windup": WINDUP_FRAMES,
        "Attack": CLIP_FRAMES["Attack"],
        "AttackLow": ATTACK_LOW_FRAMES,
        "Hit": HIT_FRAMES,
        "Death": DEATH_FRAMES,
    }


def _idle(pose, phase):
    breath = sin(tau * phase)
    look = sin(tau * phase + 0.5)
    pose.move("pelvis", UP * (0.007 * breath) + ACROSS * (0.012 * sin(tau * phase - 0.3)))
    pose.turn("pelvis", FORWARD, 1.2 * sin(tau * phase - 0.3))
    pose.turn("spine_01", ACROSS, -0.8 * breath)
    pose.turn("spine_02", ACROSS, -1.2 * breath)
    pose.turn("neck_01", ACROSS, 1.2 * breath)
    pose.turn("neck_01", UP, 3.2 * look)
    pose.turn("neck_02", UP, 2.8 * look)
    pose.turn("head", UP, 4.5 * look)
    pose.turn("head", ACROSS, -1.4 * sin(2 * tau * phase))
    pose.turn("jaw", ACROSS, 2.2 + 2.0 * max(0.0, breath))
    for side in ("l", "r"):
        pose.turn(f"arm_{side}", ACROSS, 3.0 * breath)
        pose.turn(f"forearm_{side}", ACROSS, -4.0 * breath)
    # Sinuous crocodilian swimming-tail idle sweep.
    _tail_wave(pose, phase, 3.2, 0.5, 0.65)
    return _planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    travel = gait.stance_travel(WALK_SPEED_MM_PER_S / 1000, frames, FPS, WALK_DUTY)
    bob = (0.016 * cos(2 * beat - 2 * tau * 0.28) - 0.014) * pose.size
    pose.move("pelvis", UP * bob + ACROSS * (0.022 * sin(beat)))
    pose.turn("pelvis", UP, 4.2 * sin(beat + 0.4))
    pose.turn("pelvis", FORWARD, 2.2 * sin(beat))
    pose.turn("spine_01", UP, -2.0 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.6 * sin(beat + 0.6))
    pose.turn("spine_02", FORWARD, -1.6 * sin(beat))
    pose.turn("neck_01", UP, -1.8 * sin(beat + 0.8))
    pose.turn("neck_01", ACROSS, 2.0 * cos(2 * beat - 2 * tau * 0.28))
    pose.turn("head", ACROSS, -2.2 * cos(2 * beat - 2 * tau * 0.28))
    pose.turn("head", UP, -1.2 * sin(beat + 1.0))
    pose.turn("jaw", ACROSS, 2.5)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, 6.0 * sign * sin(beat + 0.3))
        pose.turn(f"forearm_{side}", ACROSS, -6.0 * sign * sin(beat + 0.3))
    _tail_wave(pose, phase, -4.4, 0.8, 0.52)
    clearance = 0.13 * pose.size
    return {
        "l": _foot(phase, travel, WALK_DUTY, clearance, 22.0, 34.0),
        "r": _foot((phase + 0.5) % 1.0, travel, WALK_DUTY, clearance, 22.0, 34.0),
    }


def _run(pose, phase, frames):
    """Low darting river-predator ambush sprint with level jaws and sweeping paddle tail."""
    beat = tau * phase
    travel = gait.stance_travel(RUN_SPEED_MM_PER_S / 1000, frames, FPS, RUN_DUTY)
    bounce = cos(2 * beat - 2 * tau * RUN_DUTY / 2)
    pose.move(
        "pelvis",
        UP * ((-0.030 * bounce - 0.062) * pose.size)
        + ACROSS * (0.016 * sin(beat))
        + FORWARD * (0.035 * pose.size),
    )
    pose.turn("pelvis", ACROSS, 6.5 + 1.6 * bounce)
    pose.turn("pelvis", UP, 5.4 * sin(beat + 0.35))
    pose.turn("pelvis", FORWARD, 2.8 * sin(beat))
    pose.turn("spine_01", UP, -2.6 * sin(beat + 0.35))
    pose.turn("spine_02", UP, -2.2 * sin(beat + 0.55))
    pose.turn("spine_02", FORWARD, -2.2 * sin(beat))
    pose.turn("neck_01", ACROSS, 9.0 + 2.4 * bounce)
    pose.turn("neck_02", ACROSS, 4.0)
    pose.turn("head", ACROSS, -13.0 - 3.5 * bounce)
    pose.turn("jaw", ACROSS, 8.0 + 3.0 * max(0.0, bounce))
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, -12.0 + 6.0 * sign * sin(beat + 0.3))
        pose.turn(f"forearm_{side}", ACROSS, -14.0)
    for index, name in enumerate(TAIL):
        weight = 0.50 + 0.14 * index
        pose.turn(name, UP, -5.2 * weight * sin(beat - 0.42 * index))
        pose.turn(name, ACROSS, -1.5 + 1.4 * weight * cos(2 * beat - 2 * tau * RUN_DUTY / 2 - 0.5 * index))
    clearance = 0.20 * pose.size
    return {
        "l": _foot(phase, travel, RUN_DUTY, clearance, 36.0, 42.0),
        "r": _foot((phase + 0.5) % 1.0, travel, RUN_DUTY, clearance, 36.0, 42.0),
    }


def _windup(pose, phase):
    """Coiled riverbank stalking hiss: crouched hips, jaws parted, hooked fishing claws raised."""
    pulse = sin(tau * phase)
    pose.move("pelvis", UP * (-0.11 * pose.size) - FORWARD * (0.06 * pose.size))
    pose.turn("pelvis", ACROSS, 8.0)
    pose.turn("spine_01", ACROSS, 4.0)
    pose.turn("spine_02", ACROSS, 3.0)
    pose.turn("neck_01", ACROSS, -10.0 + 2.0 * pulse)
    pose.turn("neck_02", ACROSS, -6.0)
    pose.turn("head", ACROSS, 12.0 - 2.0 * pulse)
    pose.turn("jaw", ACROSS, 26.0 + 5.0 * pulse)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, -34.0 + 3.0 * pulse)
        pose.turn(f"arm_{side}", UP, sign * 18.0)
        pose.turn(f"forearm_{side}", ACROSS, -16.0)
    _tail_wave(pose, phase, 6.5, 0.7, 0.72)
    return _planted()


def _attack(pose, keys, frame):
    lean, neck, arch, head, jaw, yaw, slash = _sample(keys, frame)
    pose.turn("spine_01", ACROSS, lean * 0.40)
    pose.turn("spine_02", ACROSS, lean * 0.60)
    pose.turn("neck_01", ACROSS, neck)
    pose.turn("neck_02", ACROSS, arch)
    pose.turn("head", ACROSS, head)
    pose.turn("head", UP, yaw)
    pose.turn("neck_02", UP, yaw * 0.5)
    pose.turn("jaw", ACROSS, jaw)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, slash)
        pose.turn(f"arm_{side}", UP, sign * (-slash * 0.35))
        pose.turn(f"forearm_{side}", ACROSS, -14.0 + slash * 0.35)
        pose.turn(f"hand_{side}", ACROSS, 10.0)
    return _planted()


def _hit(pose, frame):
    _idle(pose, 0.0)
    jolt = _ease(frame / 2.0) * (1.0 - _ease((frame - 2.0) / (HIT_FRAMES - 2.0)))
    pose.nudge("pelvis", (-FORWARD * 0.06 - UP * 0.03) * jolt)
    pose.turn("pelvis", ACROSS, -2.5 * jolt)
    pose.turn("spine_01", ACROSS, -3.5 * jolt)
    pose.turn("spine_02", ACROSS, -4.5 * jolt)
    pose.turn("neck_01", ACROSS, -8.0 * jolt)
    pose.turn("head", UP, 10.0 * jolt)
    pose.turn("head", ACROSS, -5.0 * jolt)
    pose.turn("jaw", ACROSS, 22.0 * jolt)
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, 3.5 * jolt * (1.0 - 0.1 * index))
    return {side: (Vector(), 5.0 * jolt, -3.5 * jolt) for side in ("l", "r")}


def _death_body(pose, frame):
    buckle = _ease(frame / 12.0)
    roll = _ease((frame - 9.0) / (DEATH_SETTLED - 9.0))
    slump = _ease((frame - 18.0) / (DEATH_SETTLED - 18.0))
    drop = (1.18 - 0.52) * buckle + (0.52 - 0.26) * roll
    pose.move("pelvis", UP * -drop + ACROSS * (-0.16 * roll) + FORWARD * (0.05 * buckle))
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("pelvis", ACROSS, 3.0 * buckle - 3.0 * roll)
    pose.turn("spine_01", ACROSS, 4.0 * buckle)
    pose.turn("spine_02", ACROSS, 5.0 * buckle - 3.0 * slump)
    pose.turn("neck_01", ACROSS, 18.0 * buckle - 10.0 * slump)
    pose.turn("neck_02", ACROSS, 10.0 * buckle - 7.0 * slump)
    pose.turn("neck_01", UP, -8.0 * slump)
    pose.turn("neck_02", UP, -6.0 * slump)
    pose.turn("head", UP, -3.0 * slump)
    pose.turn("head", ACROSS, 6.0 * buckle - 4.0 * slump)
    pose.turn("jaw", ACROSS, 8.0 + 16.0 * buckle - 6.0 * slump)
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, -3.0 * buckle + 2.0 * slump)
        pose.turn(name, UP, DEATH_TAIL_YAW[index] * slump)
    return roll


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
    elif clip == "Windup":
        feet = _windup(pose, phase)
    elif clip == "Hit":
        feet = _hit(pose, index)
    elif clip == "Death":
        roll = _death_body(pose, min(index, DEATH_SETTLED))
        feet = None
    elif clip == "AttackLow":
        feet = _attack(pose, RIVER_SNAP_LOW, index)
    else:
        feet = _attack(pose, SNAP_SLASH, index)
    bpy.context.view_layer.update()
    if feet is None:
        feet = _death_feet(pose, roll)
    for side in ("l", "r"):
        offset, metatarsus, toes = feet[side]
        pose.leg(side, offset, metatarsus, toes)


def bake(armature, rest, scale):
    """Sample every Irritator clip at 30 Hz into its own action and NLA strip."""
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
