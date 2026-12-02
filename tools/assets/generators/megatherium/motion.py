"""Megatherium clip library for `megatherium_sloth_v1`, baked at 30 Hz.

Eight iconic Brazilian giant ground sloth mini-boss clips:
- `Idle`: heavy breathing, sniffing head scan, ear flicks, tripod tail shift
- `Walk` (950 mm/s) & `Run` (2100 mm/s): ponderous knuckle-walk and heavy rolling charge
- `Windup`: SIGNATURE MINI-BOSS TELEGRAPH — rears upright (~3.4 m tall!) bracing on hind
  feet and thick tripod tail while spreading colossal sickle claws wide and roaring!
- `Attack`: SIGNATURE CRUSHING DOUBLE CLAW SLAM — rears upright and slams both colossal
  clawed forelimbs downward in a sweeping AoE arc (contact frame 14)!
- `AttackLow`: low ground-level lateral right-foreclaw rake (contact frame 10)
- `Hit` & `Death`: heavy staggering flinch and slow colossal collapse onto its flank
"""

from math import cos, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.megatherium_family import (
    RAKE_LOW_CONTACT_FRAME,
    REAR_SLAM_CONTACT_FRAME,
    RUN_SPEED_MM_PER_S,
    SEGMENTS,
    WALK_SPEED_MM_PER_S,
)
from generators.quadruped import motion as shared
from generators.quadruped.motion import ACROSS, FORWARD, FPS, LIMBS, UP, ease, planted, sample

WALK_DUTY = 0.68
RUN_DUTY = 0.44
WALK_PHASE = {"hind_l": 0.0, "fore_l": 0.25, "hind_r": 0.5, "fore_r": 0.75}
RUN_PHASE = {"hind_l": 0.0, "hind_r": 0.14, "fore_l": 0.50, "fore_r": 0.64}
CLIP_SECONDS = {"Idle": 3.0, "Windup": 0.90, "Attack": 1.00, "AttackLow": 0.80, "Hit": 0.40, "Death": 1.467}
DEATH_SETTLED = 36
DEATH_ROLL_DEG = 78.0
# Built hind hip height at scale = 2.0 (0.48 * 2.0 = 0.96 m).
REFERENCE_HIP_M = 0.96

# Colossal Bipedal-Rearing Double Claw Slam (`Attack`, 30 frames, contact at frame 14):
# Pelvis stays grounded (`pz <= -0.02`) so BOTH hind feet and the thick conical tripod tail
# stay 100% planted on the ground while the shaggy upper body & colossal sickle claws tower high!
# frame -> (pelvis_pitch, spine_pitch, pelvis_z, pelvis_y, tail_brace, jaw, arm_lift_z, arm_spread_x, arm_reach_y)
REAR_SLAM = (
    (0, (0.0, 0.0, 0.00, 0.00, 0.0, 2.0, 0.00, 0.00, 0.00)),
    (5, (-28.0, -8.0, -0.04, -0.03, 24.0, 18.0, 0.62, 0.18, 0.04)),
    (9, (-46.0, -14.0, -0.07, -0.05, 42.0, 34.0, 1.18, 0.34, -0.08)),
    (11, (-40.0, -10.0, -0.05, -0.02, 36.0, 38.0, 1.02, 0.38, -0.22)),
    (REAR_SLAM_CONTACT_FRAME, (-10.0, 6.0, -0.05, 0.10, 12.0, 22.0, 0.06, 0.04, -0.32)),
    (18, (-5.0, 4.0, -0.05, 0.08, 6.0, 12.0, 0.02, 0.02, -0.22)),
    (24, (-2.0, 1.0, -0.02, 0.03, 2.0, 4.0, 0.00, 0.00, -0.05)),
    (30, (0.0, 0.0, 0.00, 0.00, 0.0, 2.0, 0.00, 0.00, 0.00)),
)

# Ground-level heavy right-foreclaw lateral rake (`AttackLow`, 24 frames, contact at frame 10):
# frame -> (pelvis_yaw, spine_yaw, r_x, r_y, r_z, jaw)
CLAW_RAKE = (
    (0, (0.0, 0.0, 0.00, 0.00, 0.00, 2.0)),
    (4, (-10.0, -14.0, -0.22, 0.12, 0.32, 16.0)),
    (7, (-12.0, -16.0, -0.26, 0.08, 0.36, 24.0)),
    (RAKE_LOW_CONTACT_FRAME, (12.0, 18.0, 0.22, -0.28, 0.14, 28.0)),
    (14, (10.0, 14.0, 0.16, -0.20, 0.08, 16.0)),
    (19, (3.0, 4.0, 0.04, -0.04, 0.02, 6.0)),
    (24, (0.0, 0.0, 0.00, 0.00, 0.00, 2.0)),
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
    push = (10.0 if limb == "hind" else 12.0) * push_scale
    return shared.foot(phase, travel, duty, clearance, push, fold=10.0, lift_toes=14.0)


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


def _ears(pose, back, flick_l=0.0, flick_r=0.0):
    pose.turn("ear_l", ACROSS, back + flick_l)
    pose.turn("ear_r", ACROSS, back + flick_r)


def _tail(pose, yaw, pitch_down=0.0):
    pose.turn("tail_01", UP, yaw)
    pose.turn("tail_02", UP, yaw * 0.9)
    pose.turn("tail_03", UP, yaw * 0.5)
    pose.turn("tail_01", ACROSS, pitch_down * 0.55)
    pose.turn("tail_02", ACROSS, pitch_down * 0.30)
    pose.turn("tail_03", ACROSS, pitch_down * 0.15)


def _idle(pose, phase, frames):
    breath = sin(tau * phase * 2)
    look = sin(tau * phase + 0.6)
    _move(pose, UP * (0.008 * breath * pose.size))
    pose.turn("spine_01", ACROSS, -0.8 * breath)
    pose.turn("spine_02", ACROSS, 0.6 * breath)
    pose.turn("neck", UP, 5.0 * look)
    pose.turn("neck", ACROSS, 1.8 * sin(tau * phase))
    pose.turn("head", UP, 4.5 * look)
    pose.turn("head", ACROSS, -1.6 * sin(tau * phase * 2))
    pose.turn("jaw", ACROSS, 1.5 + 1.5 * max(0.0, breath))
    index = phase * frames
    twitch = lambda at: 14.0 * max(0.0, 1.0 - abs(index - at) / 3.0)
    _ears(pose, 0.0, -twitch(24), -twitch(62))
    _tail(pose, 5.0 * sin(tau * phase + 0.4), pitch_down=1.5 * breath)
    return planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    _move(pose, (UP * (0.015 * cos(2 * beat) - 0.012) + ACROSS * (0.022 * sin(beat))) * pose.size)
    pose.turn("pelvis", FORWARD, 3.0 * sin(beat))
    pose.turn("pelvis", UP, 2.6 * sin(beat + 0.3))
    pose.turn("spine_01", UP, -1.8 * sin(beat + 0.5))
    pose.turn("spine_02", FORWARD, -2.6 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.8 * sin(beat + 0.9))
    pose.turn("neck", ACROSS, 2.2 + 2.8 * cos(2 * beat - 1.5))
    pose.turn("head", ACROSS, -1.8 * cos(2 * beat - 1.5))
    pose.turn("neck", UP, -2.4 * sin(beat + 1.1))
    pose.turn("jaw", ACROSS, 2.0)
    _ears(pose, -4.0)
    _tail(pose, -5.0 * sin(beat + 0.6))
    return _gait(phase, frames, WALK_SPEED_MM_PER_S, WALK_DUTY, WALK_PHASE, 0.11 * pose.size)


def _run(pose, phase, frames):
    """Heavy rolling bear-sloth charge gallop."""
    beat = tau * phase
    flex = sin(beat - 0.6)
    _move(pose, (UP * (0.042 * sin(beat + 0.9) - 0.032) + FORWARD * 0.025) * pose.size)
    pose.turn("pelvis", ACROSS, -5.5 * flex)
    pose.turn("spine_01", ACROSS, 3.8 * flex)
    pose.turn("spine_02", ACROSS, 3.2 * flex)
    pose.turn("pelvis", UP, 1.8 * sin(beat))
    pose.turn("neck", ACROSS, 5.0 - 4.0 * flex)
    pose.turn("head", ACROSS, -3.0 + 2.5 * flex)
    pose.turn("jaw", ACROSS, 8.0 + 3.0 * max(0.0, flex))
    _ears(pose, -24.0)
    _tail(pose, 4.0 * sin(beat), pitch_down=-6.0 - 4.0 * flex)
    return _gait(phase, frames, RUN_SPEED_MM_PER_S, RUN_DUTY, RUN_PHASE, 0.14 * pose.size, push_scale=1.25)


def _windup(pose, phase):
    """Iconic Megatherium bipedal-rearing roar telegraph: firmly grounded on hind feet & tripod tail!"""
    pulse = sin(tau * phase)
    # Keep pelvis slightly settled (`-0.065`) so BOTH hind feet stay 100% planted on the ground!
    _move(pose, (UP * (-0.065 + 0.015 * pulse) - FORWARD * 0.04) * pose.size)
    pose.turn("pelvis", ACROSS, -45.0 - 2.5 * pulse)
    pose.turn("spine_01", ACROSS, -9.0 - 1.5 * pulse)
    pose.turn("spine_02", ACROSS, -6.0)
    pose.turn("neck", ACROSS, 22.0 + 2.0 * pulse)
    pose.turn("head", ACROSS, 24.0 - 3.0 * pulse)
    pose.turn("head", UP, 6.0 * sin(tau * phase))
    pose.turn("jaw", ACROSS, 30.0 + 6.0 * pulse)
    _ears(pose, -24.0)
    # Thick tripod tail presses firmly downward onto the ground behind the pelvis.
    _tail(pose, 3.0 * pulse, pitch_down=42.0)
    feet = planted()
    for side, sign in (("l", 1.0), ("r", -1.0)):
        # Spread colossal sickle-clawed forepaws high, wide, and forward ready to slam!
        lift = Vector((sign * (0.30 + 0.04 * pulse), -0.10, 1.12 + 0.06 * pulse)) * pose.size
        feet[("fore", side)] = (lift, 38.0, 24.0)
    return feet


def _attack(pose, frame):
    """Signature reared-up double colossal sickle-claw AoE slam (contact frame 14)."""
    pelvis_p, spine_p, pz, py, tail_b, jaw, lift_z, spread_x, reach_y = sample(REAR_SLAM, frame)
    _move(pose, (UP * pz + FORWARD * py) * pose.size)
    pose.turn("pelvis", ACROSS, pelvis_p)
    pose.turn("spine_01", ACROSS, spine_p * 0.55)
    pose.turn("spine_02", ACROSS, spine_p * 0.45)
    pose.turn("neck", ACROSS, -pelvis_p * 0.45)
    pose.turn("head", ACROSS, -pelvis_p * 0.40)
    pose.turn("jaw", ACROSS, jaw)
    _ears(pose, -26.0 * min(1.0, abs(pelvis_p) / 30.0))
    _tail(pose, 0.0, pitch_down=tail_b)
    feet = planted()
    for side, sign in (("l", 1.0), ("r", -1.0)):
        offset = Vector((sign * spread_x, reach_y, lift_z)) * pose.size
        sole = 34.0 * min(1.0, lift_z / 0.80)
        toes = 24.0 * min(1.0, lift_z / 0.80)
        feet[("fore", side)] = (offset, sole, toes)
    return feet


def _attack_low(pose, frame):
    """Low ground-level lateral sweep with the colossal right foreclaw (contact frame 10)."""
    pyaw, syaw, rx, ry, rz, jaw = sample(CLAW_RAKE, frame)
    _move(pose, (UP * -0.02 + FORWARD * 0.03) * pose.size)
    pose.turn("pelvis", UP, pyaw)
    pose.turn("spine_01", UP, syaw * 0.5)
    pose.turn("spine_02", UP, syaw * 0.5)
    pose.turn("neck", UP, -syaw * 0.4)
    pose.turn("head", UP, -syaw * 0.3)
    pose.turn("jaw", ACROSS, jaw)
    _ears(pose, -18.0)
    _tail(pose, -pyaw * 0.9, pitch_down=6.0)
    feet = planted()
    feet[("fore", "r")] = (Vector((rx, ry, rz)) * pose.size, 22.0, 18.0)
    return feet


def _hit(pose, frame, frames):
    jolt = ease(frame / 2.0) * (1.0 - ease((frame - 2.0) / (frames - 2.0)))
    _move(pose, (-FORWARD * 0.05 - UP * 0.03) * (jolt * pose.size))
    pose.turn("spine_02", ACROSS, -4.5 * jolt)
    pose.turn("neck", ACROSS, -10.0 * jolt)
    pose.turn("neck", UP, 8.0 * jolt)
    pose.turn("head", UP, 7.0 * jolt)
    pose.turn("jaw", ACROSS, 18.0 * jolt)
    _ears(pose, -28.0 * jolt)
    _tail(pose, 10.0 * jolt)
    return planted()


def _death_body(pose, frame):
    buckle = ease(frame / 13.0)
    roll = ease((frame - 9.0) / (DEATH_SETTLED - 9.0))
    slump = ease((frame - 18.0) / (DEATH_SETTLED - 18.0))
    _move(pose, (UP * -(0.22 * buckle + 0.06 * roll) + ACROSS * (-0.15 * roll)) * pose.size)
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("spine_02", ACROSS, 5.0 * buckle - 3.0 * slump)
    pose.turn("neck", ACROSS, 14.0 * buckle - 8.0 * slump)
    pose.turn("neck", UP, -10.0 * slump)
    pose.turn("head", UP, -6.0 * slump)
    pose.turn("head", ACROSS, 6.0 * buckle - 4.0 * slump)
    pose.turn("jaw", ACROSS, 4.0 + 14.0 * buckle)
    _ears(pose, -18.0 * buckle)
    _tail(pose, -10.0 * slump, pitch_down=-6.0 * buckle)
    return roll


def _death_feet(pose, roll):
    turn = Quaternion(FORWARD, radians(DEATH_ROLL_DEG))
    feet = {}
    for limb, side in LIMBS:
        lower = side == "r"
        reach = Vector((0.0, -0.10 if limb == "hind" else -0.06, -0.60)) * pose.size
        resting = pose.hip(limb, side) + turn @ reach - pose.ball_rest(limb, side)
        resting.z = (0.16 if lower else 0.30) * pose.size - pose.ball_rest(limb, side).z
        feet[(limb, side)] = (Vector().lerp(resting, roll), 16.0 * roll, 10.0 * roll)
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
    elif clip == "Walk":
        feet = _walk(pose, phase, count)
    elif clip == "Run":
        feet = _run(pose, phase, count)
    elif clip == "Windup":
        feet = _windup(pose, phase)
    elif clip == "Attack":
        feet = _attack(pose, index)
    elif clip == "AttackLow":
        feet = _attack_low(pose, index)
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
    """Sample every Megatherium clip at 30 Hz into its own action and NLA strip."""
    shared.bake(armature, rest, scale, clip_frames, _pose, REFERENCE_HIP_M, SEGMENTS)
