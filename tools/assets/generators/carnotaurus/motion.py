"""Clip library for `carnotaurus_heavy_v1`, baked at 30 Hz.

Heavy bruiser locomotion and signature horn-ram / headbutt attack:
- Non-sliding digitigrade Walk (1300 mm/s) and Run (2750 mm/s) via `generators.gait`
- `Attack`: lowers twin brow horns into a bull-ram charge lunge, then snaps upward
- `AttackLow`: heavy downward snapping bite for low prey (capybara/toxodon)
- `Idle`, `Hit`, `Death` tuned for Carnotaurus's massive neck, tiny arms, and heavy tail
"""

from math import cos, pi, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.carnotaurus_family import (
    ATTACK_LOW_CONTACT_FRAME,
    ATTACK_LOW_FRAMES,
    BITE_CONTACT_FRAME,
    CLIP_FRAMES,
    RUN_SPEED_MM_PER_S,
    UPPER_BODY,
    WALK_SPEED_MM_PER_S,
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
    LAYERED,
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

WALK_DUTY = 0.58
RUN_DUTY = 0.45

# Signature Carnotaurus Horn-Ram / Bull Headbutt (`Attack`, upper-body layered):
# drops horns low on windup, drives forward-and-up through contact frame 7!
HORN_RAM = (
    (0, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
    (3, (-5.0, -12.0, -8.0, 14.0, 8.0, -6.0, -4.0)),
    (5, (4.0, 26.0, 12.0, 22.0, 14.0, 0.0, 4.0)),
    (6, (8.0, 34.0, 10.0, 10.0, 24.0, 0.0, 8.0)),
    (BITE_CONTACT_FRAME, (4.0, 10.0, -12.0, -24.0, 2.0, 4.0, 10.0)),
    (10, (2.0, 4.0, -10.0, -18.0, 4.0, -4.0, 6.0)),
    (15, (1.0, 2.0, -4.0, -6.0, 2.0, 0.0, 2.0)),
    (CLIP_FRAMES["Attack"], (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
)

# Heavy downward predatory bite (`AttackLow`).
BITE_LOW = (
    (0, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
    (4, (-3.0, -10.0, -6.0, -4.0, 24.0, 0.0, -4.0)),
    (7, (6.0, 26.0, 4.0, 0.0, 44.0, 0.0, 6.0)),
    (ATTACK_LOW_CONTACT_FRAME, (10.0, 42.0, 6.0, -6.0, 1.0, 0.0, 10.0)),
    (12, (8.0, 34.0, 4.5, -4.0, 0.0, 4.0, 8.0)),
    (16, (4.0, 16.0, 2.0, -2.0, 2.0, -2.0, 4.0)),
    (ATTACK_LOW_FRAMES, (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0)),
)


def clip_frames(hip_height):
    return {
        "Idle": CLIP_FRAMES["Idle"],
        "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Attack": CLIP_FRAMES["Attack"],
        "AttackLow": ATTACK_LOW_FRAMES,
        "Hit": HIT_FRAMES,
        "Death": DEATH_FRAMES,
    }


def _idle(pose, phase):
    breath = sin(tau * phase)
    look = sin(tau * phase + 0.5)
    pose.move("pelvis", UP * (0.006 * breath) + ACROSS * (0.010 * sin(tau * phase - 0.4)))
    pose.turn("pelvis", FORWARD, 1.0 * sin(tau * phase - 0.4))
    pose.turn("spine_01", ACROSS, -0.8 * breath)
    pose.turn("spine_02", ACROSS, -1.2 * breath)
    pose.turn("neck_01", ACROSS, 1.0 * breath)
    pose.turn("neck_01", UP, 2.0 * look)
    pose.turn("neck_02", UP, 1.8 * look)
    pose.turn("head", UP, 3.6 * look)
    pose.turn("head", ACROSS, -1.2 * sin(2 * tau * phase))
    pose.turn("jaw", ACROSS, 1.8 + 1.4 * max(0.0, breath))
    for side in ("l", "r"):
        pose.turn(f"arm_{side}", ACROSS, 1.5 * breath)
    _tail_wave(pose, phase, 1.8, 0.5, 0.55)
    return _planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    travel = gait.stance_travel(WALK_SPEED_MM_PER_S / 1000, frames, FPS, WALK_DUTY)
    bob = (0.015 * cos(2 * beat - 2 * tau * 0.28) - 0.014) * pose.size
    pose.move("pelvis", UP * bob + ACROSS * (0.022 * sin(beat)))
    pose.turn("pelvis", UP, 3.6 * sin(beat + 0.4))
    pose.turn("pelvis", FORWARD, 2.4 * sin(beat))
    pose.turn("spine_01", UP, -1.8 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.4 * sin(beat + 0.6))
    pose.turn("spine_02", FORWARD, -1.6 * sin(beat))
    pose.turn("neck_01", UP, -1.4 * sin(beat + 0.8))
    pose.turn("neck_01", ACROSS, 1.8 * cos(2 * beat - 2 * tau * 0.28))
    pose.turn("head", ACROSS, -2.0 * cos(2 * beat - 2 * tau * 0.28))
    pose.turn("head", UP, -1.0 * sin(beat + 1.0))
    pose.turn("jaw", ACROSS, 2.0)
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, 3.0 * sign * sin(beat + 0.3))
    _tail_wave(pose, phase, -3.0, 0.8, 0.44)
    clearance = 0.13 * pose.size
    return {
        "l": _foot(phase, travel, WALK_DUTY, clearance, 22.0, 34.0),
        "r": _foot((phase + 0.5) % 1.0, travel, WALK_DUTY, clearance, 22.0, 34.0),
    }


def _run(pose, phase, frames):
    """Heavy charging bull-theropod sprint: lowered horns, driving stride, level tail."""
    beat = tau * phase
    travel = gait.stance_travel(RUN_SPEED_MM_PER_S / 1000, frames, FPS, RUN_DUTY)
    bounce = cos(2 * beat - 2 * tau * RUN_DUTY / 2)
    pose.move(
        "pelvis",
        UP * ((-0.028 * bounce - 0.055) * pose.size)
        + ACROSS * (0.015 * sin(beat))
        + FORWARD * (0.03 * pose.size),
    )
    pose.turn("pelvis", ACROSS, 5.5 + 1.5 * bounce)
    pose.turn("pelvis", UP, 5.0 * sin(beat + 0.35))
    pose.turn("pelvis", FORWARD, 2.8 * sin(beat))
    pose.turn("spine_01", UP, -2.4 * sin(beat + 0.35))
    pose.turn("spine_02", UP, -2.0 * sin(beat + 0.55))
    pose.turn("spine_02", FORWARD, -2.2 * sin(beat))
    pose.turn("neck_01", ACROSS, 7.0 + 2.4 * bounce)
    pose.turn("neck_02", ACROSS, 3.5)
    pose.turn("head", ACROSS, -10.0 - 3.5 * bounce)
    pose.turn("jaw", ACROSS, 6.0 + 2.0 * max(0.0, bounce))
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"arm_{side}", ACROSS, -8.0 + 4.0 * sign * sin(beat + 0.3))
    for index, name in enumerate(TAIL):
        weight = 0.48 + 0.13 * index
        pose.turn(name, UP, -4.4 * weight * sin(beat - 0.40 * index))
        pose.turn(name, ACROSS, -1.5 + 1.4 * weight * cos(2 * beat - 2 * tau * RUN_DUTY / 2 - 0.5 * index))
    clearance = 0.19 * pose.size
    return {
        "l": _foot(phase, travel, RUN_DUTY, clearance, 36.0, 42.0),
        "r": _foot((phase + 0.5) % 1.0, travel, RUN_DUTY, clearance, 36.0, 42.0),
    }


def _attack(pose, keys, frame):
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
        pose.turn(f"arm_{side}", ACROSS, -reach * 0.5)
    return _planted()


def _hit(pose, frame):
    _idle(pose, 0.0)
    jolt = _ease(frame / 2.0) * (1.0 - _ease((frame - 2.0) / (HIT_FRAMES - 2.0)))
    pose.nudge("pelvis", (-FORWARD * 0.06 - UP * 0.03) * jolt)
    pose.turn("pelvis", ACROSS, -2.5 * jolt)
    pose.turn("spine_01", ACROSS, -3.5 * jolt)
    pose.turn("spine_02", ACROSS, -4.5 * jolt)
    pose.turn("neck_01", ACROSS, -8.0 * jolt)
    pose.turn("head", UP, 9.0 * jolt)
    pose.turn("head", ACROSS, -5.0 * jolt)
    pose.turn("jaw", ACROSS, 18.0 * jolt)
    for index, name in enumerate(TAIL):
        pose.turn(name, ACROSS, 3.5 * jolt * (1.0 - 0.1 * index))
    return {side: (Vector(), 5.0 * jolt, -3.5 * jolt) for side in ("l", "r")}


def _death_body(pose, frame):
    buckle = _ease(frame / 12.0)
    roll = _ease((frame - 9.0) / (DEATH_SETTLED - 9.0))
    slump = _ease((frame - 18.0) / (DEATH_SETTLED - 18.0))
    drop = (1.32 - 0.58) * buckle + (0.58 - 0.30) * roll
    pose.move("pelvis", UP * -drop + ACROSS * (-0.18 * roll) + FORWARD * (0.05 * buckle))
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("pelvis", ACROSS, 3.0 * buckle - 3.0 * roll)
    pose.turn("spine_01", ACROSS, 4.0 * buckle)
    pose.turn("spine_02", ACROSS, 5.0 * buckle - 3.0 * slump)
    pose.turn("neck_01", ACROSS, 20.0 * buckle - 12.0 * slump)
    pose.turn("neck_02", ACROSS, 10.0 * buckle - 8.0 * slump)
    pose.turn("neck_01", UP, -8.0 * slump)
    pose.turn("neck_02", UP, -6.0 * slump)
    pose.turn("head", UP, -3.0 * slump)
    pose.turn("head", ACROSS, 6.0 * buckle - 4.0 * slump)
    pose.turn("jaw", ACROSS, 6.0 + 14.0 * buckle - 6.0 * slump)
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
    elif clip == "Hit":
        feet = _hit(pose, index)
    elif clip == "Death":
        roll = _death_body(pose, min(index, DEATH_SETTLED))
        feet = None
    elif clip == "AttackLow":
        feet = _attack(pose, BITE_LOW, index)
    else:
        feet = _attack(pose, HORN_RAM, index)
    bpy.context.view_layer.update()
    if feet is None:
        feet = _death_feet(pose, roll)
    for side in ("l", "r"):
        offset, metatarsus, toes = feet[side]
        pose.leg(side, offset, metatarsus, toes)


def bake(armature, rest, scale):
    """Sample every Carnotaurus clip at 30 Hz into its own action and NLA strip."""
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
