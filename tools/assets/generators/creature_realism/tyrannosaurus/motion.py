"""Author bipedal IK contacts, gaze, cranial gestures and combat performances."""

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


def ease(v):
    v = max(0, min(1, v))
    return v * v * (3 - 2 * v)


def bake(arm, bones):
    targets, helpers, constraints = {}, [], []
    for side, s in (("l", 1), ("r", -1)):
        ankle = bones[f"foot_{side}"][0]
        knee = bones[f"shin_{side}"][0]
        target = bpy.data.objects.new(f"target_{side}", None)
        pole = bpy.data.objects.new(f"pole_{side}", None)
        for obj in (target, pole):
            bpy.context.collection.objects.link(obj)
        target.location = ankle
        pole.location = knee + Vector((s * 0.2, -2, 0))
        ik = _calibrate_pole_angle(
            arm, f"thigh_{side}", f"shin_{side}", target, pole, knee
        )
        constraints.append((arm.pose.bones[f"shin_{side}"], ik))
        helpers.extend((target, pole))
        targets[side] = (target, ankle, f"foot_{side}")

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
                "Walk": 1.8,
                "Run": 4.6,
                "Charge": 5.6,
                "Start": 1.3,
                "Stop": 1.2,
            }.get(clip, 0.0)
            locomotion = speed > 0 or clip.startswith("Turn")
            if locomotion:
                duty = 0.66 if clip == "Walk" or clip.startswith("Turn") else 0.52
                distance = speed * n / 30 * duty if speed else 0.46
                stride = 0.13 if speed < 2 else 0.29
                for side, s in (("l", 1), ("r", -1)):
                    fu = (u + (0.0 if s > 0 else 0.5)) % 1
                    target, base, _ = targets[side]
                    pos, _, toe = _foot_cycle(fu, duty, distance, stride, base)
                    if clip.startswith("Turn"):
                        pos.x += s * 0.16 * sin(2 * pi * fu)
                    target.location = pos
                    arm.pose.bones[f"toe_{side}"].rotation_quaternion = _q(toe * 0.55)
                drop = -0.055 * cos(2 * phase)
                roll = 1.55 * osc
                pitch = (7.0 if speed > 3 else 2.0) + 2 * cos(phase * 2)
                if clip == "Start":
                    pitch *= ease(3 * u)
                    reach = 0.22 * envelope
                if clip == "Stop":
                    pitch = -6 * envelope
                    reach = -0.19 * envelope
                tail = 4.7 if speed > 3 else 3.6
                if clip.startswith("Turn"):
                    head_yaw = (1 if clip.endswith("Left") else -1) * (7 + 5 * osc)
            elif clip in ("SniffGround", "Feed"):
                pitch = (46 if clip == "Feed" else 38) * envelope
                drop = -0.43 * envelope
                reach = 0.32 * envelope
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
            elif clip in ("Bite", "HeavyBite"):
                contact = (
                    family.BITE_CONTACT_FRAME
                    if clip == "Bite"
                    else family.HEAVY_BITE_CONTACT_FRAME
                ) / n
                open_jaw = ease(u / (contact * 0.71)) * (
                    1 - ease((u - contact * 0.71) / (contact * 0.29))
                )
                strike = ease((u - contact * 0.5) / (contact * 0.5)) * (
                    1 - ease((u - contact) / (1 - contact))
                )
                pitch = -10 * open_jaw + (25 if clip == "HeavyBite" else 16) * strike
                jaw = (40 if clip == "HeavyBite" else 30) * open_jaw + 3 * strike
                reach = 0.34 * strike
            elif clip == "TailSweep":
                wind = ease(u / 0.21) * (1 - ease((u - 0.21) / 0.15))
                swing = ease((u - 0.19) / 0.12) * (1 - ease((u - 0.36) / 0.54))
                twist = 17 * wind - 23 * swing
                head_yaw = -18 * wind + 22 * swing
            elif clip == "Hit":
                pitch = -11 * envelope
                head_yaw = 15 * envelope
                reach = -0.19 * envelope
            elif clip == "Death":
                fall = ease((u - 0.12) / 0.65)
                pitch = 21 * fall
                roll = 82 * fall
                drop = -2.77 * fall
                reach = -0.29 * fall
                jaw = 15 * fall
                head_yaw = 21 * fall
                for key, (t, base, _) in targets.items():
                    t.location = base + Vector((0.91 * fall, -0.45 * fall, 0.32 * fall))
            arm.pose.bones["pelvis"].location = Vector(
                (0.03 * osc if locomotion else 0, -reach, drop)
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
                arm.pose.bones[f"lid_{side}"].location = Vector((0, 0, -0.079 * blink))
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

    for name, n in FRAMES.items():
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
