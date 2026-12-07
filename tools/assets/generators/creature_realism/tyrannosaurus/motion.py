"""Author bipedal IK contacts, gaze, cranial gestures and combat performances for Tyrannosaurus rex.

Supports both the 13.13 m colossal wild boss (`scale=1.0`, 20 clips) and the 7.40 m
playable apex mount (`scale=0.5636`, `mount_mode=True`, 22 clips adding `Attack` & `AttackLow`)
with all linear translations & foot strides cleanly scaled to leg length!
"""

from math import cos, pi, sin
import bpy
from mathutils import Vector
from ..brontosaurus.motion import (
    _calibrate_pole_angle,
    _foot_cycle,
    _q,
    _record_and_bake,
)
from .. import common
from ... import theropod_colossal_family as family

FRAMES = dict(
    Idle=120,
    Breathe=108,
    Walk=54,
    Run=31,
    Start=36,
    Stop=34,
    TurnLeft=64,
    TurnRight=64,
    SniffGround=120,
    LookAround=108,
    HeadShake=60,
    Roar=66,
    Alert=90,
    Bite=30,
    HeavyBite=48,
    Charge=28,
    TailSweep=48,
    Feed=138,
    Hit=21,
    Death=108,
)

MOUNT_EXTRA_FRAMES = dict(
    Attack=26,
    AttackLow=34,
)


def ease(v):
    v = max(0, min(1, v))
    return v * v * (3 - 2 * v)


def bake(arm, bones, scale=1.0, mount_mode=False):
    targets, helpers, constraints = {}, [], []
    sc = float(scale)
    for side, s in (("l", 1), ("r", -1)):
        ankle = bones[f"foot_{side}"][0]
        knee = bones[f"shin_{side}"][0]
        target = bpy.data.objects.new(f"target_{side}", None)
        pole = bpy.data.objects.new(f"pole_{side}", None)
        for obj in (target, pole):
            bpy.context.collection.objects.link(obj)
        target.location = ankle
        pole.location = knee + Vector((s * 0.2 * sc, -2.0 * sc, 0.0))
        ik = _calibrate_pole_angle(
            arm, f"thigh_{side}", f"shin_{side}", target, pole, knee
        )
        constraints.append((arm.pose.bones[f"shin_{side}"], ik))
        helpers.extend((target, pole))
        targets[side] = (target, ankle, f"foot_{side}")

    walk_mps = (family.MOUNT_WALK_SPEED_MM_PER_S if mount_mode else family.WALK_SPEED_MM_PER_S) / 1000.0
    run_mps = (family.MOUNT_RUN_SPEED_MM_PER_S if mount_mode else family.RUN_SPEED_MM_PER_S) / 1000.0
    charge_mps = (family.MOUNT_CHARGE_SPEED_MM_PER_S if mount_mode else family.CHARGE_SPEED_MM_PER_S) / 1000.0

    def anim(clip, frames):
        def pose(u, frame, n):
            phase = 2 * pi * u
            osc = sin(phase)
            envelope = sin(pi * u) ** 2
            breath = 0.5 - 0.5 * cos(phase)
            pitch = 0.0
            jaw = 0.5
            head_yaw = 0.0
            tail = 3.0
            twist = 0.0
            roll = 0.0
            drop = 0.0
            reach = 0.0
            speed = {
                "Walk": walk_mps,
                "Run": run_mps,
                "Charge": charge_mps,
                "Start": walk_mps * 0.72,
                "Stop": walk_mps * 0.66,
            }.get(clip, 0.0)
            locomotion = speed > 0 or clip.startswith("Turn")
            if locomotion:
                fast = clip in ("Run", "Charge")
                duty = 0.64 if (clip == "Walk" or clip.startswith("Turn") or not fast) else 0.48
                # Cap stride length safely to anatomical leg swing envelope so feet stay flat and natural
                distance = min(speed * n / 30.0 * duty, 1.48 * sc) if speed else 0.46 * sc
                stride_lift = (0.28 if fast else 0.14) * sc
                for side, s in (("l", 1), ("r", -1)):
                    fu = (u + (0.0 if s > 0 else 0.5)) % 1
                    target, base, _ = targets[side]
                    pos, _, toe = _foot_cycle(fu, duty, distance, stride_lift, base)
                    if clip.startswith("Turn"):
                        pos.x += s * 0.16 * sc * sin(2 * pi * fu)
                    target.location = pos
                    arm.pose.bones[f"toe_{side}"].rotation_quaternion = _q(toe * 0.55)
                drop = (-0.055 * sc) * cos(2 * phase)
                roll = 1.55 * osc
                pitch = (6.5 if fast else 2.0) + 2.0 * cos(phase * 2)
                if clip == "Start":
                    pitch *= ease(3 * u)
                    reach = 0.22 * sc * envelope
                if clip == "Stop":
                    pitch = -6 * envelope
                    reach = -0.19 * sc * envelope
                tail = 4.7 if fast else 3.6
                if clip.startswith("Turn"):
                    head_yaw = (1 if clip.endswith("Left") else -1) * (7 + 5 * osc)
            elif clip in ("SniffGround", "Feed"):
                pitch = (46 if clip == "Feed" else 38) * envelope
                drop = -0.43 * sc * envelope
                reach = 0.32 * sc * envelope
                jaw = (6 + 5 * sin(3 * phase)) * envelope
                head_yaw = 6 * sin(phase) * envelope
            elif clip in ("LookAround", "HeadShake"):
                head_yaw = (
                    (24 if clip == "LookAround" else 27)
                    * sin(phase * (1 if clip == "LookAround" else 3))
                    * envelope
                )
                pitch = -8 * envelope
                roll = 3 * osc
            elif clip == "Alert":
                pitch = -12 + 1.8 * osc
                head_yaw = 8 * sin(phase)
                tail = 1.8
            elif clip == "Roar":
                rasp = ease(u / 0.22) * (1 - ease((u - 0.51) / 0.42))
                pitch = -26 * rasp
                jaw = 44 * rasp
                head_yaw = 4 * sin(phase) * rasp
            elif clip in ("Bite", "HeavyBite", "Attack", "AttackLow"):
                is_heavy = clip in ("HeavyBite", "AttackLow")
                contact = (
                    0.36 if clip == "Attack"
                    else 0.42 if clip == "AttackLow"
                    else (family.BITE_CONTACT_FRAME if clip == "Bite" else family.HEAVY_BITE_CONTACT_FRAME) / n
                )
                open_jaw = ease(u / (contact * 0.71)) * (
                    1 - ease((u - contact * 0.71) / (contact * 0.29))
                )
                strike = ease((u - contact * 0.5) / (contact * 0.5)) * (
                    1 - ease((u - contact) / (1 - contact))
                )
                pitch = (-10 if clip != "AttackLow" else -6) * open_jaw + (26 if is_heavy else 18) * strike
                jaw = (42 if is_heavy else 34) * open_jaw + 3 * strike
                reach = (0.36 if is_heavy else 0.30) * sc * strike
                if clip == "AttackLow":
                    drop = -0.22 * sc * strike
            elif clip == "TailSweep":
                wind = ease(u / 0.21) * (1 - ease((u - 0.21) / 0.15))
                swing = ease((u - 0.19) / 0.12) * (1 - ease((u - 0.36) / 0.54))
                twist = 17 * wind - 23 * swing
                head_yaw = -18 * wind + 22 * swing
            elif clip == "Hit":
                pitch = -11 * envelope
                head_yaw = 15 * envelope
                reach = -0.19 * sc * envelope
            elif clip == "Death":
                fall = ease((u - 0.12) / 0.65)
                pitch = 21 * fall
                roll = 82 * fall
                drop = -2.77 * sc * fall
                reach = -0.29 * sc * fall
                jaw = 15 * fall
                head_yaw = 21 * fall
                for key, (t, base, _) in targets.items():
                    t.location = base + Vector((0.91 * sc * fall, -0.45 * sc * fall, 0.32 * sc * fall))
            arm.pose.bones["pelvis"].location = Vector(
                (0.03 * sc * osc if locomotion else 0.0, -reach, drop)
            )
            arm.pose.bones["pelvis"].rotation_quaternion = _q(0, roll, twist * 0.22)
            for i in range(1, 4):
                arm.pose.bones[f"spine_{i:02}"].rotation_quaternion = _q(
                    0.85 * breath + pitch * 0.10, 0, head_yaw * 0.04
                )
                arm.pose.bones[f"neck_{i:02}"].rotation_quaternion = _q(
                    pitch * 0.18 + 0.55 * breath, 0, head_yaw * 0.17
                )
            arm.pose.bones["head"].rotation_quaternion = _q(
                pitch * 0.19, roll * 0.05, head_yaw * 0.36
            )
            arm.pose.bones["jaw"].rotation_quaternion = _q(jaw)
            blink = max(0, 1 - abs(u - 0.76) / 0.025) ** 1.2
            for side, s in (("l", 1), ("r", -1)):
                arm.pose.bones[f"eye_{side}"].rotation_quaternion = _q(
                    0, 0, s * (1.5 * osc + head_yaw * 0.12)
                )
                arm.pose.bones[f"lid_{side}"].location = Vector((0, 0, -0.072 * sc * blink))
                arm.pose.bones[f"arm_{side}"].rotation_quaternion = _q(
                    s * osc * 3 if locomotion else 0.75 * breath
                )
            for i in range(1, 7):
                arm.pose.bones[f"tail_{i:02}"].rotation_quaternion = _q(
                    0.48 * cos(phase - 0.46 * i),
                    0,
                    twist * (0.4 + 0.13 * i)
                    + tail * sin(phase - i * 0.46) * (0.38 + 0.08 * i),
                )

        return pose

    clip_map = dict(FRAMES)
    if mount_mode:
        # Tighter stride durations for responsive playable mount feel
        clip_map["Walk"] = 44
        clip_map["Run"] = 26
        clip_map.update(MOUNT_EXTRA_FRAMES)

    for name, n in clip_map.items():
        _record_and_bake(
            arm,
            name,
            n,
            anim(name, n),
            targets,
            loop=name in family.LOOPS,
            translate_bones=("pelvis", "lid_l", "lid_r"),
        )
    common.strip_constraints_and_helpers(constraints, helpers)
    arm.animation_data.action = None
