"""Toxodon clip library for the `ungulate_quadruped_v1` rig, baked at 30 Hz (SR13).

Legs are the shared planted-foot solve (`generators.quadruped.motion`). Walk
is a slow lateral-sequence walk, Run a heavy transverse gallop and Charge a
faster head-down gallop; their cycle lengths come from the built hind hip
height through `generators.gait`, so stance feet never slide at the registry
locomotion speeds. Attack is a headbutt that rears slightly and swings the
head forward and up, connecting at `BUTT_CONTACT_FRAME`. Windup is the
charge anticipation: head lowered, weight back, the right fore hoof pawing.
"""

from math import cos, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.quadruped import motion as shared
from generators.quadruped.motion import ACROSS, FORWARD, FPS, LIMBS, UP
from generators.quadruped.motion import ease, planted, sample
from generators.toxodon_family import (CHARGE_SPEED_MM_PER_S, RUN_SPEED_MM_PER_S, SEGMENTS,
                                       WALK_SPEED_MM_PER_S)

WALK_DUTY = 0.66
RUN_DUTY = 0.40
CHARGE_DUTY = 0.36
WALK_PHASE = {"hind_l": 0.0, "fore_l": 0.25, "hind_r": 0.5, "fore_r": 0.75}
# A transverse gallop: hind pair, then the fore pair, leading with the right.
RUN_PHASE = {"hind_l": 0.0, "hind_r": 0.10, "fore_l": 0.48, "fore_r": 0.58}
CLIP_SECONDS = {"Idle": 3.0, "Graze": 2.5, "Attack": 0.8, "Windup": 0.8, "Hit": 0.367, "Death": 1.4}
BUTT_CONTACT_FRAME = 11
DEATH_SETTLED = 34
DEATH_ROLL_DEG = 80.0
# Built hind hip height of the 2.9 m reference animal at authoring scale x 2.
REFERENCE_HIP_M = 1.0

# Headbutt key poses: frame -> (drive, rise, spine, neck, head, jaw, ears). Meters at the reference size, degrees.
BUTT = (
    (0, (0.00, 0.00, 0.0, 0.0, 0.0, 1.0, 0.0)),
    (4, (-0.10, 0.02, -2.5, 16.0, 14.0, 2.0, -12.0)),
    (7, (-0.12, 0.04, -4.0, 24.0, 18.0, 3.0, -24.0)),
    (BUTT_CONTACT_FRAME, (0.16, 0.03, 3.0, -16.0, -18.0, 6.0, -30.0)),
    (14, (0.13, 0.01, 2.0, -10.0, -12.0, 4.0, -26.0)),
    (19, (0.04, 0.00, 0.5, -2.0, -3.0, 2.0, -10.0)),
    (24, (0.00, 0.00, 0.0, 0.0, 0.0, 1.0, 0.0)),
)


def clip_frames(hip_height):
    frames = {"Idle": round(CLIP_SECONDS["Idle"] * FPS), "Graze": round(CLIP_SECONDS["Graze"] * FPS),
              "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
              "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
              "Charge": gait.cycle_frames(CHARGE_SPEED_MM_PER_S / 1000, hip_height, FPS)}
    for clip in ("Attack", "Windup", "Hit", "Death"):
        frames[clip] = round(CLIP_SECONDS[clip] * FPS)
    return frames


def _foot(phase, travel, duty, clearance, limb, push_scale=1.0):
    """Heavy feet: a shorter heel lift and toe curl than the capybara's."""
    push = (12.0 if limb == "hind" else 10.0) * push_scale
    return shared.foot(phase, travel, duty, clearance, push, fold=10.0, lift_toes=16.0)


def _gait(phase, frames, speed_mm, duty, offsets, clearance, push_scale=1.0):
    return shared.gait_feet(phase, frames, speed_mm, duty, offsets, clearance,
                            lambda at, travel, limb: _foot(at, travel, duty, clearance, limb, push_scale))


def _move(pose, vector):
    """Offset the pelvis by `vector` final meters (the rig is authored at half size)."""
    pose.move("pelvis", vector / pose.scale)


def _ears(pose, back, flick_l=0.0, flick_r=0.0):
    pose.turn("ear_l", ACROSS, back + flick_l)
    pose.turn("ear_r", ACROSS, back + flick_r)


def _tail(pose, swing, lift=0.0):
    pose.turn("tail_01", UP, swing)
    pose.turn("tail_02", UP, swing * 1.4)
    pose.turn("tail_01", ACROSS, -lift)


def _idle(pose, phase, frames):
    breath = sin(tau * phase * 2)
    look = sin(tau * phase + 0.8)
    _move(pose, UP * (0.006 * breath * pose.size))
    pose.turn("spine_01", ACROSS, -0.6 * breath)
    pose.turn("spine_02", ACROSS, 0.5 * breath)
    pose.turn("neck", UP, 4.0 * look)
    pose.turn("neck", ACROSS, 1.2 * sin(tau * phase))
    pose.turn("head", UP, 3.0 * look)
    pose.turn("head", ACROSS, -1.0 * sin(tau * phase * 2 + 0.4))
    pose.turn("jaw", ACROSS, 1.0 + 1.0 * max(0.0, sin(tau * phase * 4)))
    index = phase * frames

    def twitch(at):
        return 18.0 * max(0.0, 1.0 - abs(index - at) / 3.0)

    _ears(pose, 0.0, -twitch(20) - twitch(26), -twitch(64))
    _tail(pose, 9.0 * sin(tau * phase * 2 + 0.3))
    return planted()


def _graze(pose, phase):
    chew = sin(tau * phase * 3)
    sway = sin(tau * phase)
    _move(pose, (UP * -0.010 + FORWARD * 0.015) * pose.size)
    pose.turn("spine_02", ACROSS, 5.0)
    pose.turn("neck", ACROSS, 26.0 + 2.0 * sway)
    pose.turn("neck", UP, 5.0 * sway)
    pose.turn("head", ACROSS, 20.0 + 2.0 * chew)
    pose.turn("head", UP, 3.0 * sin(tau * phase * 2))
    pose.turn("jaw", ACROSS, 4.0 + 4.0 * max(0.0, chew))
    _ears(pose, -6.0, 5.0 * max(0.0, sin(tau * phase * 2)), 0.0)
    _tail(pose, 7.0 * sin(tau * phase))
    return planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    _move(pose, (UP * (0.012 * cos(2 * beat) - 0.010) + ACROSS * (0.014 * sin(beat))) * pose.size)
    pose.turn("pelvis", FORWARD, 2.2 * sin(beat))
    pose.turn("pelvis", UP, 2.0 * sin(beat + 0.3))
    pose.turn("spine_01", UP, -1.4 * sin(beat + 0.5))
    pose.turn("spine_02", FORWARD, -1.8 * sin(beat + 0.4))
    pose.turn("spine_02", UP, -1.2 * sin(beat + 0.9))
    pose.turn("neck", ACROSS, 2.0 + 2.5 * cos(2 * beat - 1.6))
    pose.turn("head", ACROSS, -1.5 * cos(2 * beat - 1.6))
    pose.turn("neck", UP, -2.0 * sin(beat + 1.2))
    pose.turn("jaw", ACROSS, 1.5)
    _ears(pose, -3.0)
    _tail(pose, -6.0 * sin(beat + 0.8))
    return _gait(phase, frames, WALK_SPEED_MM_PER_S, WALK_DUTY, WALK_PHASE, 0.10 * pose.size)


def _gallop(pose, phase, frames, speed_mm, duty, head_down):
    """Heavy gallop: the back flexes as the hind feet land and extends at fore push-off."""
    beat = tau * phase
    flex = sin(beat - 0.6)
    _move(pose, (UP * (0.040 * sin(beat + 0.9) - 0.030) + FORWARD * 0.02) * pose.size)
    pose.turn("pelvis", ACROSS, -5.0 * flex)
    pose.turn("spine_01", ACROSS, 3.5 * flex)
    pose.turn("spine_02", ACROSS, 3.0 * flex)
    pose.turn("pelvis", UP, 1.2 * sin(beat))
    pose.turn("neck", ACROSS, head_down - 4.0 * flex)
    pose.turn("head", ACROSS, -head_down * 0.55 + 2.5 * flex)
    pose.turn("jaw", ACROSS, 3.0)
    _ears(pose, -28.0)
    _tail(pose, 4.0 * sin(beat), lift=10.0 + 6.0 * flex)
    return _gait(phase, frames, speed_mm, duty, RUN_PHASE, 0.13 * pose.size, push_scale=1.3)


def _attack(pose, frame):
    drive, rise, spine, neck, head, jaw, ears = sample(BUTT, frame)
    _move(pose, (FORWARD * drive + UP * rise) * pose.size)
    pose.turn("pelvis", ACROSS, spine)
    pose.turn("spine_01", ACROSS, spine * 0.5)
    pose.turn("spine_02", ACROSS, spine * 0.8)
    pose.turn("neck", ACROSS, neck)
    pose.turn("head", ACROSS, head)
    pose.turn("jaw", ACROSS, jaw)
    _ears(pose, ears)
    _tail(pose, 0.0, lift=6.0 * max(0.0, drive) / 0.16)
    # The hind feet roll onto their toes as the body drives forward.
    roll = 12.0 * max(0.0, drive) / 0.16
    feet = planted()
    for side in ("l", "r"):
        feet[("hind", side)] = (Vector(), roll, -roll * 0.5)
    return feet


def _windup(pose, phase):
    """Head low, weight back, the right fore hoof scraping the ground once per loop."""
    beat = tau * phase
    _move(pose, (-FORWARD * (0.05 + 0.01 * sin(beat)) - UP * 0.03) * pose.size)
    pose.turn("pelvis", ACROSS, 3.0)
    pose.turn("spine_02", ACROSS, 4.0)
    pose.turn("neck", ACROSS, 22.0 + 2.0 * sin(beat))
    pose.turn("head", ACROSS, -10.0)
    pose.turn("neck", UP, 3.0 * sin(beat + 0.5))
    pose.turn("jaw", ACROSS, 3.0)
    _ears(pose, -26.0)
    _tail(pose, 12.0 * sin(beat * 2), lift=8.0)
    feet = planted()
    # Paw: lift and scrape backward through the first 60% of the loop.
    paw = min(1.0, phase / 0.6)
    lift = sin(paw * tau / 2) if phase < 0.6 else 0.0
    scrape = (0.5 - paw) * 0.22 * pose.size if phase < 0.6 else -0.11 * pose.size * (1.0 - ease((phase - 0.6) / 0.4))
    feet[("fore", "r")] = (Vector((0.0, scrape, 0.06 * pose.size * lift)), 10.0 * lift, 8.0 * lift)
    return feet


def _hit(pose, frame, frames):
    jolt = ease(frame / 2.0) * (1.0 - ease((frame - 2.0) / (frames - 2.0)))
    _move(pose, (-FORWARD * 0.05 - UP * 0.03) * (jolt * pose.size))
    pose.turn("spine_02", ACROSS, -4.0 * jolt)
    pose.turn("neck", ACROSS, -10.0 * jolt)
    pose.turn("neck", UP, 8.0 * jolt)
    pose.turn("head", UP, 7.0 * jolt)
    pose.turn("jaw", ACROSS, 12.0 * jolt)
    _ears(pose, -30.0 * jolt)
    _tail(pose, 14.0 * jolt)
    return planted()


def _death_body(pose, frame):
    buckle = ease(frame / 12.0)
    roll = ease((frame - 8.0) / (DEATH_SETTLED - 8.0))
    slump = ease((frame - 17.0) / (DEATH_SETTLED - 17.0))
    # Folded legs, then the flank: the pelvis ends about a body half-width up.
    _move(pose, (UP * -(0.22 * buckle + 0.05 * roll) + ACROSS * (-0.14 * roll)) * pose.size)
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("spine_02", ACROSS, 5.0 * buckle - 3.0 * slump)
    pose.turn("neck", ACROSS, 16.0 * buckle - 10.0 * slump)
    pose.turn("neck", UP, -12.0 * slump)
    pose.turn("head", UP, -6.0 * slump)
    pose.turn("head", ACROSS, 6.0 * buckle - 5.0 * slump)
    pose.turn("jaw", ACROSS, 3.0 + 9.0 * buckle)
    _ears(pose, -20.0 * buckle)
    _tail(pose, -12.0 * slump, lift=-4.0 * buckle)
    return roll


def _death_feet(pose, roll):
    """Feet stay planted while the legs fold, then lie out from the body."""
    turn = Quaternion(FORWARD, radians(DEATH_ROLL_DEG))
    feet = {}
    for limb, side in LIMBS:
        lower = side == "r"
        reach = Vector((0.0, -0.10 if limb == "hind" else -0.06, -0.62)) * pose.size
        resting = pose.hip(limb, side) + turn @ reach - pose.ball_rest(limb, side)
        # Heavy feet: the ball lies a foot's radius above the ground.
        resting.z = (0.17 if lower else 0.30) * pose.size - pose.ball_rest(limb, side).z
        feet[(limb, side)] = (Vector().lerp(resting, roll), 16.0 * roll, 8.0 * roll)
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
        feet = _gallop(pose, phase, count, RUN_SPEED_MM_PER_S, RUN_DUTY, 2.0)
    elif clip == "Charge":
        feet = _gallop(pose, phase, count, CHARGE_SPEED_MM_PER_S, CHARGE_DUTY, 18.0)
    elif clip == "Attack":
        feet = _attack(pose, index)
    elif clip == "Windup":
        feet = _windup(pose, phase)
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
    shared.bake(armature, rest, scale, clip_frames, _pose, REFERENCE_HIP_M, SEGMENTS)
