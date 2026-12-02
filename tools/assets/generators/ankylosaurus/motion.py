"""Ankylosaurus Tank Mount clip library for `ankylosaurus_tank_v1`, baked at 30 Hz.

Eight distinct living-fortress clips built on the shared planted-foot quadruped IK:
- `Idle`: calm armored breathing, low horned head scan, heavy tail-club hover sway
- `Walk` (1.0 m/s): ponderous armored tank march with steady counter-balancing club
- `Run` (2.0 m/s): heavy lumbering armored charge trot, head lowered like a ram
- `Windup`: Fortress Brace & Tail-Coil telegraph (hunkers low, coils club left)
- `Attack`: signature 140-degree AoE Tail-Club Sweep smashing everything around!
- `AttackLow`: close-range horned skull shove / frontal ram
- `Hit`: stolid heavy-armor flinch
- `Death`: heavy legs fold and armored fortress settles solidly to the flank
"""

from math import cos, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.ankylosaurus_family import (
    HEAD_SHOVE_CONTACT_FRAME,
    RUN_SPEED_MM_PER_S,
    SEGMENTS,
    TAIL_SWEEP_CONTACT_FRAME,
    WALK_SPEED_MM_PER_S,
)
from generators.quadruped import motion as shared
from generators.quadruped.motion import ACROSS, FORWARD, FPS, LIMBS, UP, ease, planted, sample

WALK_DUTY = 0.70
RUN_DUTY = 0.50
WALK_PHASE = {"hind_l": 0.0, "fore_l": 0.25, "hind_r": 0.5, "fore_r": 0.75}
RUN_PHASE = {"hind_l": 0.0, "fore_r": 0.06, "hind_r": 0.5, "fore_l": 0.56}
CLIP_SECONDS = {"Idle": 2.8, "Windup": 0.733, "Attack": 0.90, "AttackLow": 0.733, "Hit": 0.367, "Death": 1.333}
DEATH_SETTLED = 32
DEATH_ROLL_DEG = 64.0
# Built hind hip height at scale = 2.0 (0.41 * 2.0 = 0.82 m).
REFERENCE_HIP_M = 0.82

# Signature AoE Tail-Club Sweep (`Attack`, 27 frames, contact at frame 12):
# frame -> (pelvis_yaw, spine_yaw, tail1_yaw, tail2_yaw, tail3_yaw, tail_lift, drop)
TAIL_SWEEP = (
    (0, (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
    (5, (-14.0, 8.0, -34.0, -28.0, -14.0, 10.0, -0.04)),
    (8, (-18.0, 10.0, -44.0, -36.0, -18.0, 14.0, -0.05)),
    (TAIL_SWEEP_CONTACT_FRAME, (16.0, -10.0, 38.0, 34.0, 18.0, 8.0, -0.02)),
    (16, (20.0, -12.0, 44.0, 38.0, 20.0, 4.0, -0.01)),
    (21, (8.0, -4.0, 16.0, 12.0, 6.0, 2.0, 0.0)),
    (27, (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
)

# Frontal Horned Head Shove (`AttackLow`, 22 frames, contact at frame 9):
# frame -> (drive, drop, neck_pitch, head_pitch, tail_yaw)
HEAD_SHOVE = (
    (0, (0.0, 0.0, 0.0, 0.0, 0.0)),
    (4, (-0.08, -0.04, 16.0, 12.0, -14.0)),
    (HEAD_SHOVE_CONTACT_FRAME, (0.14, -0.02, -14.0, -16.0, 16.0)),
    (14, (0.08, -0.01, -6.0, -8.0, 8.0)),
    (22, (0.0, 0.0, 0.0, 0.0, 0.0)),
)


def clip_frames(hip_height):
    frames = {
        "Idle": round(CLIP_SECONDS["Idle"] * FPS),
        "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
    }
    for clip in ("Windup", "Attack", "AttackLow", "Hit", "Death"):
        frames[clip] = round(CLIP_SECONDS[clip] * FPS)
    return frames


def _move(pose, vector):
    pose.move("pelvis", vector / pose.scale)


def _foot(phase, travel, duty, clearance, limb, push_scale=1.0):
    push = (9.0 if limb == "hind" else 8.0) * push_scale
    return shared.foot(phase, travel, duty, clearance, push, fold=8.0, lift_toes=12.0)


def _gait(phase, frames, speed_mm, duty, offsets, clearance, push_scale=1.0):
    return shared.gait_feet(
        phase,
        frames,
        speed_mm,
        duty,
        offsets,
        clearance,
        lambda at, travel, limb: _foot(at, travel, duty, clearance, limb, push_scale),
    )


def _tail(pose, yaw1, yaw2=None, yaw3=None, lift=0.0):
    yaw2 = yaw1 * 0.85 if yaw2 is None else yaw2
    yaw3 = yaw1 * 0.45 if yaw3 is None else yaw3
    pose.turn("tail_01", UP, yaw1)
    pose.turn("tail_02", UP, yaw2)
    pose.turn("tail_03", UP, yaw3)
    pose.turn("tail_01", ACROSS, -lift)
    pose.turn("tail_02", ACROSS, -lift * 0.5)


def _idle(pose, phase):
    breath = sin(tau * phase * 2)
    look = sin(tau * phase + 0.6)
    _move(pose, UP * (0.006 * breath * pose.size))
    pose.turn("spine_01", ACROSS, -0.5 * breath)
    pose.turn("spine_02", ACROSS, 0.5 * breath)
    pose.turn("neck", UP, 4.5 * look)
    pose.turn("neck", ACROSS, 1.5 * sin(tau * phase))
    pose.turn("head", UP, 4.0 * look)
    pose.turn("jaw", ACROSS, 1.2 + 1.0 * max(0.0, breath))
    _tail(pose, 8.0 * sin(tau * phase + 0.4), lift=4.0 + 1.5 * breath)
    return planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    _move(pose, (UP * (0.010 * cos(2 * beat) - 0.008) + ACROSS * (0.016 * sin(beat))) * pose.size)
    pose.turn("pelvis", FORWARD, 2.0 * sin(beat))
    pose.turn("pelvis", UP, 2.2 * sin(beat + 0.3))
    pose.turn("spine_01", UP, -1.6 * sin(beat + 0.5))
    pose.turn("spine_02", FORWARD, -1.6 * sin(beat + 0.4))
    pose.turn("neck", ACROSS, 2.5 + 2.0 * cos(2 * beat - 1.4))
    pose.turn("head", ACROSS, -1.5 * cos(2 * beat - 1.4))
    pose.turn("neck", UP, -2.5 * sin(beat + 1.0))
    pose.turn("jaw", ACROSS, 1.5)
    _tail(pose, -9.0 * sin(beat + 0.6), lift=6.0)
    return _gait(phase, frames, WALK_SPEED_MM_PER_S, WALK_DUTY, WALK_PHASE, 0.08 * pose.size)


def _run(pose, phase, frames):
    """Heavy armored tank charge trot: low horned skull, stiff shell, sweeping club tail."""
    beat = tau * phase
    _move(pose, (UP * (0.018 * cos(2 * beat) - 0.016) + FORWARD * 0.025 + ACROSS * (0.020 * sin(beat))) * pose.size)
    pose.turn("pelvis", FORWARD, 2.8 * sin(beat))
    pose.turn("pelvis", UP, 3.2 * sin(beat + 0.2))
    pose.turn("spine_01", UP, -2.0 * sin(beat + 0.4))
    pose.turn("spine_02", ACROSS, 3.0)
    pose.turn("neck", ACROSS, 12.0 + 2.5 * cos(2 * beat))
    pose.turn("head", ACROSS, -6.0)
    pose.turn("jaw", ACROSS, 3.0)
    _tail(pose, -12.0 * sin(beat + 0.5), lift=10.0 + 2.5 * cos(2 * beat))
    return _gait(phase, frames, RUN_SPEED_MM_PER_S, RUN_DUTY, RUN_PHASE, 0.11 * pose.size, push_scale=1.2)


def _windup(pose, phase):
    """Fortress Brace: hunkers low into shell and coils tail club far left ready to smash!"""
    shiver = sin(tau * phase * 2)
    _move(pose, (UP * -0.055 - FORWARD * 0.03) * pose.size)
    pose.turn("pelvis", UP, -12.0 + 2.0 * shiver)
    pose.turn("spine_01", UP, 6.0)
    pose.turn("spine_02", UP, 6.0)
    pose.turn("neck", ACROSS, 14.0)
    pose.turn("head", ACROSS, -8.0)
    pose.turn("jaw", ACROSS, 4.0)
    _tail(pose, -34.0 + 4.0 * shiver, -28.0, -14.0, lift=12.0)
    return planted()


def _tail_sweep(pose, frame):
    """Signature 140-degree AoE Tail-Club Sweep smashing targets on both flanks!"""
    pelvis_yaw, spine_yaw, t1, t2, t3, lift, drop = sample(TAIL_SWEEP, frame)
    _move(pose, UP * (drop * pose.size))
    pose.turn("pelvis", UP, pelvis_yaw)
    pose.turn("spine_01", UP, spine_yaw * 0.55)
    pose.turn("spine_02", UP, spine_yaw * 0.45)
    pose.turn("neck", UP, -pelvis_yaw * 0.5)
    pose.turn("head", UP, -pelvis_yaw * 0.35)
    pose.turn("neck", ACROSS, 6.0)
    pose.turn("jaw", ACROSS, 6.0)
    _tail(pose, t1, t2, t3, lift=lift)
    return planted()


def _head_shove(pose, frame):
    drive, drop, neck, head, tail_yaw = sample(HEAD_SHOVE, frame)
    _move(pose, (FORWARD * drive + UP * drop) * pose.size)
    pose.turn("neck", ACROSS, neck)
    pose.turn("head", ACROSS, head)
    pose.turn("jaw", ACROSS, 5.0)
    _tail(pose, tail_yaw, lift=8.0)
    return planted()


def _hit(pose, frame, frames):
    jolt = ease(frame / 2.0) * (1.0 - ease((frame - 2.0) / (frames - 2.0)))
    _move(pose, (-FORWARD * 0.035 - UP * 0.025) * (jolt * pose.size))
    pose.turn("neck", ACROSS, -7.0 * jolt)
    pose.turn("neck", UP, 6.0 * jolt)
    pose.turn("head", UP, 6.0 * jolt)
    pose.turn("jaw", ACROSS, 8.0 * jolt)
    _tail(pose, 10.0 * jolt, lift=5.0 * jolt)
    return planted()


def _death_body(pose, frame):
    buckle = ease(frame / 11.0)
    roll = ease((frame - 8.0) / (DEATH_SETTLED - 8.0))
    slump = ease((frame - 16.0) / (DEATH_SETTLED - 16.0))
    _move(pose, (UP * -(0.24 * buckle + 0.06 * roll) + ACROSS * (-0.12 * roll)) * pose.size)
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("neck", ACROSS, 14.0 * buckle - 6.0 * slump)
    pose.turn("head", UP, -10.0 * slump)
    pose.turn("jaw", ACROSS, 3.0 + 7.0 * buckle)
    _tail(pose, -16.0 * slump, lift=-6.0 * buckle)
    return roll


def _death_feet(pose, roll):
    turn = Quaternion(FORWARD, radians(DEATH_ROLL_DEG))
    feet = {}
    for limb, side in LIMBS:
        lower = side == "r"
        reach = Vector((0.0, -0.06, -0.52)) * pose.size
        resting = pose.hip(limb, side) + turn @ reach - pose.ball_rest(limb, side)
        resting.z = (0.14 if lower else 0.26) * pose.size - pose.ball_rest(limb, side).z
        feet[(limb, side)] = (Vector().lerp(resting, roll), 14.0 * roll, 6.0 * roll)
    return feet


def _pose(pose, clip, index, frames):
    for bone in pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    count = frames[clip]
    phase = index % count / count
    roll = None
    if clip == "Idle":
        feet = _idle(pose, phase)
    elif clip == "Walk":
        feet = _walk(pose, phase, count)
    elif clip == "Run":
        feet = _run(pose, phase, count)
    elif clip == "Windup":
        feet = _windup(pose, phase)
    elif clip == "Attack":
        feet = _tail_sweep(pose, index)
    elif clip == "AttackLow":
        feet = _head_shove(pose, index)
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
        pose.leg(limb, side, offset, sole, toes, stable_plane=clip in ("Walk", "Run"))


def bake(armature, rest, scale):
    """Sample every clip at 30 Hz into its own action and NLA strip."""
    shared.bake(armature, rest, scale, clip_frames, _pose, REFERENCE_HIP_M, SEGMENTS)
