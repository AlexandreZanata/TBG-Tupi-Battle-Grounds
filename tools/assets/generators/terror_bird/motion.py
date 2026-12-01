"""Clip library for `terror_bird_v1`, baked at 30 Hz.

Eight distinct clips tailored to an agile predatory flightless terror bird:
- `Idle`: alert avian head-cocks, breathing chest, subtle tail-fan flicks
- `Walk` (1.6 m/s) & `Run` (3.8 m/s): fast ostrich/cassowary stride with flared balance wings
- `Windup`: unmistakable telegraph crouching low, spreading wings, rearing hooked beak high
- `Attack`: lethal downward hooked Beak Cleave / Dive through contact frame 7
- `AttackLow`: rapid ground peck/snap
- `Hit` & `Death`: stagger recoil and side collapse
"""

from math import cos, pi, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.terror_bird_family import (
    ATTACK_LOW_CONTACT_FRAME,
    CLIP_FRAMES,
    RUN_SPEED_MM_PER_S,
    STRIKE_CONTACT_FRAME,
    UPPER_BODY,
    WALK_SPEED_MM_PER_S,
)
from generators.theropod_sr.motion import (
    ACROSS,
    DEATH_ROLL_DEG,
    FORWARD,
    FPS,
    Pose,
    UP,
    _death_feet,
    _ease,
    _foot,
    _planted,
    _sample,
)

WALK_DUTY = 0.54
RUN_DUTY = 0.38
TAIL = ("tail_01", "tail_02", "tail_03")
DEATH_SETTLED = 30
LAYERED = {"Attack": UPPER_BODY, "AttackLow": UPPER_BODY}

# Signature Terror Bird Beak-Cleave Dive (`Attack`, contact frame 7):
# (lean, neck, arch, head, jaw, yaw, wing_flare)
BEAK_CLEAVE = (
    (0, (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
    (3, (-6.0, -22.0, -14.0, -16.0, 34.0, 0.0, 32.0)),
    (5, (4.0, 14.0, 6.0, -8.0, 38.0, 0.0, 40.0)),
    (STRIKE_CONTACT_FRAME, (12.0, 44.0, 18.0, 18.0, 2.0, 0.0, 26.0)),
    (10, (10.0, 36.0, 12.0, 12.0, 0.0, 6.0, 18.0)),
    (15, (4.0, 14.0, 4.0, 4.0, 3.0, -3.0, 8.0)),
    (CLIP_FRAMES["Attack"], (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
)

# Low ground snap (`AttackLow`).
PECK_LOW = (
    (0, (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
    (4, (-4.0, -14.0, -8.0, -8.0, 28.0, 0.0, 20.0)),
    (ATTACK_LOW_CONTACT_FRAME, (14.0, 52.0, 22.0, 20.0, 2.0, 0.0, 24.0)),
    (12, (8.0, 32.0, 12.0, 10.0, 2.0, 4.0, 12.0)),
    (CLIP_FRAMES["AttackLow"], (0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0)),
)


def clip_frames(hip_height):
    return {
        "Idle": CLIP_FRAMES["Idle"],
        "Walk": gait.cycle_frames(WALK_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Run": gait.cycle_frames(RUN_SPEED_MM_PER_S / 1000, hip_height, FPS),
        "Windup": CLIP_FRAMES["Windup"],
        "Attack": CLIP_FRAMES["Attack"],
        "AttackLow": CLIP_FRAMES["AttackLow"],
        "Hit": CLIP_FRAMES["Hit"],
        "Death": CLIP_FRAMES["Death"],
    }


def _tail_fan(pose, phase, yaw, pitch):
    for index, name in enumerate(TAIL):
        w = 0.65 + 0.20 * index
        pose.turn(name, UP, yaw * w * sin(tau * phase - 0.4 * index))
        pose.turn(name, ACROSS, pitch * w * cos(tau * phase - 0.4 * index))


def _flare_wings(pose, spread_deg, pitch_deg=0.0):
    for side, sign in (("l", 1), ("r", -1)):
        pose.turn(f"wing_{side}", UP, sign * spread_deg)
        pose.turn(f"wing_{side}", FORWARD, -sign * spread_deg * 0.45)
        pose.turn(f"wing_{side}", ACROSS, pitch_deg)
        pose.turn(f"forewing_{side}", UP, sign * spread_deg * 0.5)


def _idle(pose, phase):
    breath = sin(tau * phase)
    # Sharp avian alert head scans!
    scan = sin(tau * phase + 0.4) + 0.4 * sin(2 * tau * phase)
    pose.move("pelvis", UP * (0.008 * breath))
    pose.turn("spine_01", ACROSS, -1.2 * breath)
    pose.turn("spine_02", ACROSS, -1.6 * breath)
    pose.turn("neck_01", ACROSS, 1.8 * breath)
    pose.turn("neck_01", UP, 3.0 * scan)
    pose.turn("neck_02", UP, 2.8 * scan)
    pose.turn("head", UP, 5.5 * scan)
    pose.turn("head", FORWARD, 2.5 * sin(2 * tau * phase))
    pose.turn("jaw", ACROSS, 1.5 + 1.5 * max(0.0, breath))
    _flare_wings(pose, 3.0 + 2.0 * max(0.0, breath))
    _tail_fan(pose, phase, 2.5, 1.8)
    return _planted()


def _walk(pose, phase, frames):
    beat = tau * phase
    travel = gait.stance_travel(WALK_SPEED_MM_PER_S / 1000, frames, FPS, WALK_DUTY)
    bob = (0.018 * cos(2 * beat - 2 * tau * 0.25) - 0.015) * pose.size
    pose.move("pelvis", UP * bob + ACROSS * (0.018 * sin(beat)))
    pose.turn("pelvis", UP, 3.8 * sin(beat + 0.35))
    pose.turn("pelvis", FORWARD, 2.2 * sin(beat))
    pose.turn("spine_01", UP, -2.0 * sin(beat + 0.35))
    # Classic rhythmic avian head-bob counter-stabilization!
    pose.turn("neck_01", ACROSS, 4.5 * sin(2 * beat))
    pose.turn("neck_02", ACROSS, -3.5 * sin(2 * beat))
    pose.turn("head", ACROSS, -2.0 * sin(2 * beat))
    pose.turn("jaw", ACROSS, 2.0)
    _flare_wings(pose, 8.0 + 4.0 * abs(sin(beat)))
    _tail_fan(pose, phase, -3.5, 2.2)
    clearance = 0.14 * pose.size
    return {
        "l": _foot(phase, travel, WALK_DUTY, clearance, 26.0, 42.0),
        "r": _foot((phase + 0.5) % 1.0, travel, WALK_DUTY, clearance, 26.0, 42.0),
    }


def _run(pose, phase, frames):
    """High-speed cursorial pursuit sprint: forward lean, neck extended, wings flared!"""
    beat = tau * phase
    travel = gait.stance_travel(RUN_SPEED_MM_PER_S / 1000, frames, FPS, RUN_DUTY)
    bounce = cos(2 * beat - 2 * tau * RUN_DUTY / 2)
    pose.move(
        "pelvis",
        UP * ((-0.036 * bounce - 0.072) * pose.size)
        + ACROSS * (0.015 * sin(beat))
        + FORWARD * (0.04 * pose.size),
    )
    pose.turn("pelvis", ACROSS, 9.0 + 2.0 * bounce)
    pose.turn("pelvis", UP, 6.0 * sin(beat + 0.35))
    pose.turn("pelvis", FORWARD, 3.5 * sin(beat))
    pose.turn("spine_01", UP, -3.2 * sin(beat + 0.35))
    pose.turn("spine_02", ACROSS, 4.0)
    # Forward predatory pursuit posture with beak aimed straight ahead!
    pose.turn("neck_01", ACROSS, 14.0 + 3.5 * bounce)
    pose.turn("neck_02", ACROSS, -6.0)
    pose.turn("head", ACROSS, -16.0 - 4.0 * bounce)
    pose.turn("jaw", ACROSS, 10.0 + 3.0 * max(0.0, bounce))
    _flare_wings(pose, 28.0 + 10.0 * abs(sin(beat)), pitch_deg=-8.0)
    _tail_fan(pose, phase, -5.5, 3.0)
    clearance = 0.22 * pose.size
    return {
        "l": _foot(phase, travel, RUN_DUTY, clearance, 42.0, 50.0),
        "r": _foot((phase + 0.5) % 1.0, travel, RUN_DUTY, clearance, 42.0, 50.0),
    }


def _windup(pose, frame):
    """Unmistakable predatory telegraph before beak dive: crouch low, flare wings, pull beak back menacingly!"""
    t = _ease(frame / (CLIP_FRAMES["Windup"] * 0.7))
    shiver = sin(frame * 1.4) * 1.8 * t
    pose.move("pelvis", UP * (-0.10 * pose.size * t) - FORWARD * (0.06 * pose.size * t))
    pose.turn("pelvis", ACROSS, 8.0 * t)
    pose.turn("spine_01", ACROSS, -3.0 * t)
    # S-coil the neck back while keeping the hooked beak aimed forward at prey!
    pose.turn("neck_01", ACROSS, -12.0 * t)
    pose.turn("neck_02", ACROSS, -6.0 * t)
    pose.turn("head", ACROSS, 10.0 * t + shiver)
    pose.turn("jaw", ACROSS, 24.0 * t)
    _flare_wings(pose, 26.0 * t, pitch_deg=-8.0 * t)
    for name in TAIL:
        pose.turn(name, ACROSS, -7.0 * t)
    return _planted()


def _strike(pose, keys, frame):
    lean, neck, arch, head, jaw, yaw, wing_flare = _sample(keys, frame)
    pose.turn("spine_01", ACROSS, lean * 0.45)
    pose.turn("spine_02", ACROSS, lean * 0.55)
    pose.turn("neck_01", ACROSS, neck)
    pose.turn("neck_02", ACROSS, arch)
    pose.turn("head", ACROSS, head)
    pose.turn("head", UP, yaw)
    pose.turn("jaw", ACROSS, jaw)
    _flare_wings(pose, wing_flare)
    return _planted()


def _hit(pose, frame):
    _idle(pose, 0.0)
    jolt = _ease(frame / 2.0) * (1.0 - _ease((frame - 2.0) / (CLIP_FRAMES["Hit"] - 2.0)))
    pose.nudge("pelvis", (-FORWARD * 0.08 - UP * 0.04) * jolt)
    pose.turn("spine_02", ACROSS, -7.0 * jolt)
    pose.turn("neck_01", ACROSS, -14.0 * jolt)
    pose.turn("head", UP, 14.0 * jolt)
    pose.turn("jaw", ACROSS, 28.0 * jolt)
    _flare_wings(pose, 38.0 * jolt, pitch_deg=-10.0 * jolt)
    return {side: (Vector(), 7.0 * jolt, -4.0 * jolt) for side in ("l", "r")}


def _death_body(pose, frame):
    buckle = _ease(frame / 10.0)
    roll = _ease((frame - 8.0) / (DEATH_SETTLED - 8.0))
    slump = _ease((frame - 16.0) / (DEATH_SETTLED - 16.0))
    drop = (1.12 - 0.46) * buckle + (0.46 - 0.22) * roll
    pose.move("pelvis", UP * -drop + ACROSS * (-0.15 * roll) + FORWARD * (0.04 * buckle))
    pose.turn("pelvis", FORWARD, DEATH_ROLL_DEG * roll)
    pose.turn("neck_01", ACROSS, 24.0 * buckle - 10.0 * slump)
    pose.turn("neck_02", ACROSS, 14.0 * buckle - 6.0 * slump)
    pose.turn("head", ACROSS, 10.0 * buckle)
    pose.turn("jaw", ACROSS, 18.0 * buckle - 6.0 * slump)
    _flare_wings(pose, 32.0 * buckle * (1.0 - 0.5 * slump))
    for name in TAIL:
        pose.turn(name, ACROSS, -4.0 * buckle + 3.0 * slump)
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
        feet = _windup(pose, index)
    elif clip == "Hit":
        feet = _hit(pose, index)
    elif clip == "Death":
        roll = _death_body(pose, min(index, DEATH_SETTLED))
        feet = None
    elif clip == "AttackLow":
        feet = _strike(pose, PECK_LOW, index)
    else:
        feet = _strike(pose, BEAK_CLEAVE, index)
    bpy.context.view_layer.update()
    if feet is None:
        feet = _death_feet(pose, roll)
    for side in ("l", "r"):
        offset, metatarsus, toes = feet[side]
        pose.leg(side, offset, metatarsus, toes)


def bake(armature, rest, scale):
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
