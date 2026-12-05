"""Base human clip library for `humanoid_v2`, baked at 30 Hz (AF06, AF07, ART-006).

A clip frame is a `Body`: the pelvis offset and turn, the torso lean, and
armature-space targets for both ankles and wrists that two-bone solves
reach. Bones are oriented from their direction and a pole (the knee or
elbow direction) relative to their own rest frame, so a knee bends the same
way however far the thigh turns, and no roll convention leaks in.

On-foot clips stand in ground space: Walk and Run plant each stance foot
and move it backward at the registry locomotion speed, so the client's
playback scaling keeps feet still. Mounted clips are in seat space: the
client puts the rest-pose `socket_seat` on the mount's `socket_rider`
(ART-007-I07), the ground lies `mounting.SEAT_HEIGHT_M` below it and the
stirrups and horn are where `equipment.saddle` builds them. Mount starts,
and Dismount ends, standing `mounting.MOUNT_SIDE_M` to the mount's left
(+X) on that ground, facing forward in the first Idle pose; both meet
RideIdle's first pose at the seat.
"""

from dataclasses import dataclass, field
from math import cos, pi, radians, sin, sqrt, tau

import bpy
from mathutils import Matrix, Quaternion, Vector

from generators import gait, humanoid_digits as digits, humanoid_hand_poses as hand_poses, mounting
from generators.equipment.saddle import HORN, SEAT_ALONG, STIRRUP
from generators.humanoid_family import RUN_SPEED_MM_PER_S, WALK_SPEED_MM_PER_S

from . import shoulders

FPS = 30
ACROSS = Vector((1.0, 0.0, 0.0))  # +rotation pitches a forward-pointing bone down
UP = Vector((0.0, 0.0, 1.0))
FORWARD = Vector((0.0, -1.0, 0.0))
SIDES = ("l", "r")
SIGN = {"l": 1.0, "r": -1.0}
# Named hand poses per clip as (left, right); clips not listed close both hands by their `curl` channel.
# The client re-poses the hand that holds a weapon from its presentation profile, so these are what
# remote, distant and unarmed bodies show.
WEAPON_CLIPS = ("Aim", "Shoot", "Reload", "RideAim", "RideShoot", "RideReload")
CLIP_HANDS = {clip: ("LongWeaponSupport", "SidearmGrip") for clip in WEAPON_CLIPS}
CLIP_HANDS.update({
    "Idle": ("RelaxedHand", "SidearmGrip"), "Walk": ("RelaxedHand", "SidearmGrip"),
    "Run": ("RelaxedHand", "SidearmGrip"), "RideIdle": ("SaddleGrip", "SidearmGrip"),
    "RideWalk": ("SaddleGrip", "SidearmGrip"), "RideRun": ("SaddleGrip", "SidearmGrip"),
    "Mount": ("SaddleGrip", "SaddleGrip"), "Dismount": ("SaddleGrip", "SaddleGrip"),
    "Hit": ("OpenHand", "SidearmGrip"), "Death": ("OpenHand", "OpenHand"),
})
FRAMES = {
    "Idle": 72, "Walk": 28, "Run": 18, "Hit": 12, "Death": 48,
    "Mount": 42, "Dismount": 33, "RideIdle": 60, "RideWalk": 30, "RideRun": 22,
    "Aim": 48, "Shoot": 16, "Reload": 32,
    "RideAim": 60, "RideShoot": 16, "RideReload": 32,
}
WALK_DUTY, RUN_DUTY = 0.62, 0.36


def ease(value):
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


def _frame(direction, pole):
    """A rotation whose Y follows `direction` and whose X leans toward `pole`."""
    y = direction.normalized()
    x = pole - y * pole.dot(y)
    if x.length < 1e-6:
        x = y.orthogonal()
    x.normalize()
    return Matrix((x, y, x.cross(y))).transposed().to_quaternion()


@dataclass
class Limb:
    target: Vector
    pole: Vector
    pitch: float = 0.0  # foot pitch (+ toes up) or wrist flex (+ toward the palm)
    curl: float = 0.0  # toes, or fingers closing (0 open, 1 fist)
    # Optional world-space (pitch, roll, yaw) degrees for `socket_weapon_right`.
    weapon_rot: tuple = None


@dataclass
class Body:
    shift: Vector = field(default_factory=Vector)
    yaw: float = 0.0
    tilt: float = 0.0
    lean: float = 0.0
    roll: float = 0.0
    twist: float = 0.0
    head: tuple = (0.0, 0.0)
    feet: dict = field(default_factory=dict)
    hands: dict = field(default_factory=dict)


def _mix(a, b, t):
    return a + (b - a) * t


def _mix_rot(a, b, t):
    if a is None and b is None:
        return None
    ra = a if a is not None else b
    rb = b if b is not None else a
    return (_mix(ra[0], rb[0], t), _mix(ra[1], rb[1], t), _mix(ra[2], rb[2], t))


def blend(a, b, t):
    def limbs(x, y):
        return {side: Limb(x[side].target.lerp(y[side].target, t), x[side].pole.lerp(y[side].pole, t).normalized(),
                           _mix(x[side].pitch, y[side].pitch, t), _mix(x[side].curl, y[side].curl, t),
                           _mix_rot(x[side].weapon_rot, y[side].weapon_rot, t))
                for side in SIDES}
    return Body(a.shift.lerp(b.shift, t), _mix(a.yaw, b.yaw, t), _mix(a.tilt, b.tilt, t), _mix(a.lean, b.lean, t),
                _mix(a.roll, b.roll, t), _mix(a.twist, b.twist, t),
                (_mix(a.head[0], b.head[0], t), _mix(a.head[1], b.head[1], t)),
                limbs(a.feet, b.feet), limbs(a.hands, b.hands))


def keyed(keys, frame):
    """Ease between (frame, Body) keys."""
    for (first, a), (last, b) in zip(keys, keys[1:]):
        if frame <= last:
            return blend(a, b, ease((frame - first) / (last - first)))
    return keys[-1][1]


class Rig:
    """Rest data and pose writes in armature space at one sampled frame."""

    def __init__(self, armature, rest, seat, scale=1.0, survivor=False):
        self.survivor = survivor
        self.scale_body = scale
        self.bones = armature.pose.bones
        self.rest = {name: (Vector(head), Vector(tail)) for name, (head, tail) in rest.items()}
        self.seat = Vector(seat)
        for bone in self.bones:
            bone.rotation_mode = "QUATERNION"

    def ankle(self, side):
        return self.rest[f"shin_{side}"][1].copy()

    def wrist(self, side):
        return self.rest[f"forearm_{side}"][1].copy()

    def _rest_rotation(self, name):
        return self.bones[name].bone.matrix_local.to_quaternion()

    def _set_world(self, name, parent_rotation, wanted):
        bone = self.bones[name]
        rest = bone.parent.bone.matrix_local.to_quaternion().inverted() @ bone.bone.matrix_local.to_quaternion()
        bone.rotation_quaternion = (parent_rotation @ rest).inverted() @ wanted

    def turn(self, name, axis, degrees):
        bone = self.bones[name]
        local = self._rest_rotation(name).inverted() @ axis
        bone.rotation_quaternion = bone.rotation_quaternion @ Quaternion(local, radians(degrees))

    def _aim(self, name, rest_pole, direction, pole):
        head, tail = self.rest[name]
        return _frame(direction, pole) @ _frame(tail - head, rest_pole).inverted() @ self._rest_rotation(name)

    def _solve(self, upper, lower, target, pole, rest_pole):
        """Two-bone reach from the posed upper head to `target`, bending toward `pole`."""
        root_rest, mid_rest = self.rest[upper]
        end_rest = self.rest[lower][1]
        first, second = (mid_rest - root_rest).length, (end_rest - mid_rest).length
        root = self.bones[upper].head.copy()
        reach = target - root
        distance = min(first + second - 1e-4, max(abs(first - second) + 1e-4, reach.length))
        direction = reach.normalized()
        bend = pole - direction * pole.dot(direction)
        bend = bend.normalized() if bend.length > 1e-6 else direction.orthogonal().normalized()
        along = (first * first - second * second + distance * distance) / (2 * distance)
        mid = root + direction * along + bend * sqrt(max(0.0, first * first - along * along))
        end = root + direction * distance
        upper_rotation = self._aim(upper, rest_pole, mid - root, bend)
        lower_rotation = self._aim(lower, rest_pole, end - mid, bend)
        self._set_world(upper, self.bones[upper].parent.matrix.to_quaternion(), upper_rotation)
        self._set_world(lower, upper_rotation, lower_rotation)
        return lower_rotation

    def leg(self, side, limb, heading):
        shin = self._solve(f"thigh_{side}", f"shin_{side}", limb.target, limb.pole, FORWARD)
        turn = Quaternion(UP, radians(heading)) @ Quaternion(ACROSS, radians(-limb.pitch))
        foot = turn @ self._rest_rotation(f"foot_{side}")
        toe = turn @ Quaternion(ACROSS, radians(-limb.curl)) @ self._rest_rotation(f"toe_{side}")
        self._set_world(f"foot_{side}", shin, foot)
        self._set_world(f"toe_{side}", foot, toe)

    def hand(self, side, pose):
        """Pose the digits of one hand from a `humanoid_hand_poses` table (angles from the rest hand)."""
        s = SIGN[side]
        joints, seconds = hand_poses.deltas(hand_poses.clamp(pose))
        for digit, angle in seconds:
            if angle:
                self.turn(f"{digit}_01_{side}", Vector(digits.axis_to_world(digits.secondary_axis(digit), s)), angle)
        for digit, joint, delta in joints:
            if delta:
                axis = Vector(digits.axis_to_world(digits.flexion_axis(digit, joint), s))
                self.turn(f"{digit}_{joint + 1:02d}_{side}", axis, delta)

    def arm(self, side, limb, pose=None):
        forearm = self._solve(f"upperarm_{side}", f"forearm_{side}", limb.target, limb.pole, Vector((0.0, 1.0, 0.0)))
        axis = Vector((0.0, SIGN[side], 0.0))
        if limb.weapon_rot is not None:
            pitch_deg, roll_deg, yaw_deg = limb.weapon_rot
            world_rot = (Quaternion(UP, radians(yaw_deg))
                         @ Quaternion(ACROSS, radians(pitch_deg))
                         @ Quaternion(FORWARD, radians(roll_deg)))
            self._set_world(f"hand_{side}", forearm, world_rot @ self._rest_rotation(f"hand_{side}"))
        else:
            self.turn(f"hand_{side}", axis, limb.pitch)
        # Every knuckle closes on its own joint: a named grip, or the clip's curl between relaxed and closed.
        self.hand(side, hand_poses.POSES[pose] if pose else hand_poses.curl_pose(limb.curl))

    def apply(self, body, clip, phase):
        for bone in self.bones:
            bone.rotation_quaternion = Quaternion()
            bone.location = Vector()
        pelvis = self.bones["pelvis"]
        pelvis.location = self._rest_rotation("pelvis").inverted() @ body.shift
        self.turn("pelvis", UP, body.yaw)
        self.turn("pelvis", ACROSS, body.tilt)
        self.turn("pelvis", FORWARD, body.roll * 0.4)
        for name, share in (("spine_01", 0.30), ("spine_02", 0.35), ("spine_03", 0.35)):
            self.turn(name, ACROSS, body.lean * share)
            self.turn(name, UP, body.twist * share)
            self.turn(name, FORWARD, body.roll * share * 0.6)
        self.turn("neck", ACROSS, body.head[0] * 0.4)
        self.turn("head", ACROSS, body.head[0] * 0.6)
        self.turn("neck", UP, body.head[1] * 0.4)
        self.turn("head", UP, body.head[1] * 0.6)
        # Move the arm roots before solving either wrist, preserving grip and stirrup contacts.
        for side in SIDES:
            reach = (body.shift.y - body.hands[side].target.y) / self.scale_body
            protract, elevate = shoulders.sample(clip, phase, side, reach)
            self.turn(f"clavicle_{side}", UP, -SIGN[side] * protract)
            self.turn(f"clavicle_{side}", FORWARD, SIGN[side] * elevate)
        bpy.context.view_layer.update()
        named = CLIP_HANDS.get(clip, (None, None))
        for side, pose in zip(SIDES, named):
            self.leg(side, body.feet[side], 0.0 if clip in ("Walk", "Run") else body.yaw)
            self.arm(side, body.hands[side], pose)


# ---- on foot (ground space) ------------------------------------------------

def _hand_x(rig, base_x, hip_pad, shoulder_pad):
    """Lateral wrist offset clearing both the body's hip/thigh width and its shoulder girdle."""
    s = rig.scale_body
    hip_l = rig.rest["thigh_l"][0].x
    shoulder_l = rig.rest["upperarm_l"][0].x
    return max(base_x * s, hip_l + hip_pad * s, shoulder_l + shoulder_pad * s)


def _rest_arms(rig, sway=0.0, lift=0.0):
    hands = {}
    s = rig.scale_body
    x_l = _hand_x(rig, 0.245, 0.165, 0.065)
    x_r = -_hand_x(rig, 0.235, 0.155, 0.055)
    # Left arm hangs relaxed; right hand carries Besta Tupi cleanly at low-ready.
    hands["l"] = Limb(Vector((x_l, (0.028 - sway) * s, (0.880 + lift) * s)),
                      Vector((0.55, 1.0, 0.0)).normalized(), 8.0, 0.25)
    hands["r"] = Limb(Vector((x_r, (-0.060 + sway * 0.5) * s, (0.945 + lift) * s)),
                      Vector((-0.55, 0.85, -0.25)).normalized(), 0.0, 0.88,
                      weapon_rot=(32.0, -8.0, -16.0))
    return hands


def _planted(rig, shift=Vector()):
    return {side: Limb(rig.ankle(side) + shift, FORWARD.copy()) for side in SIDES}


def idle(rig, phase, shift=Vector()):
    breath = sin(tau * phase * (1 if rig.survivor else 2))
    look = sin(tau * phase + 0.7)
    body = Body(shift=shift + Vector((0.012 * sin(tau * phase), 0.0, -0.008 + 0.003 * breath)),
                tilt=1.0, lean=2.0 - 0.8 * breath, roll=-1.5 * sin(tau * phase), head=(-1.0 + 1.0 * breath, 6.0 * look),
                feet=_planted(rig, Vector((shift.x, shift.y, shift.z))))
    body.hands = _rest_arms(rig, lift=0.004 * breath)
    if rig.survivor:
        # Stand on the left leg, let the right knee yield and balance the chest above the pelvis.
        body.shift.x += .014
        body.shift.z -= .006
        body.roll -= 1.6
        body.twist += 2.2 + .55 * breath
        body.head = (body.head[0] - .7, 4.2 * look)
        body.hands["l"].target += Vector((0.0, -.012, -.010)) * rig.scale_body
        body.hands["l"].curl = .33
    pelvis_sway = body.shift.x - shift.x
    for side in SIDES:
        body.hands[side].target += shift
        body.hands[side].target.x += pelvis_sway
    return body


def _foot(phase, travel, duty, clearance):
    """Ankle offset (back, up) and foot pitch for one loop phase; contact at 0."""
    back, up, stance, swing = gait.foot_track(phase, travel, duty, clearance)
    if stance is not None:
        strike = max(0.0, 1.0 - stance / 0.15)
        heel = ease((stance - 0.62) / 0.38)
        return back, 0.009 * strike, 5.0 * strike - 31.0 * heel, 25.0 * heel
    landing = ease((swing - 0.55) / 0.45)
    pitch = -31.0 * (1.0 - ease(swing / 0.55)) + 5.0 * landing
    return back, up + 0.009 * landing, pitch, 25.0 * (1.0 - swing)


def _gait(rig, phase, frames, speed_mm, duty, clearance):
    travel = gait.stance_travel(speed_mm / 1000, frames, FPS, duty)
    feet = {}
    for side, offset in (("l", 0.0), ("r", 0.5)):
        back, up, pitch, toes = _foot((phase - offset) % 1.0, travel, duty, clearance)
        # Roll around the planted ball, compensating the ankle as the heel lifts.
        ball = rig.rest[f"toe_{side}"][0]
        ankle = rig.ankle(side)
        rolled = Quaternion(ACROSS, radians(-pitch)) @ (ball - ankle)
        target = ball + Vector((0.0, back, up)) - rolled
        feet[side] = Limb(target, Vector((0.0, -1.0, -0.2)).normalized(), pitch, toes)
    return feet


def walk(rig, phase):
    s = rig.scale_body
    beat = tau * phase
    body = Body(shift=Vector((0.014 * sin(beat + 0.4), 0.0, -0.062 + 0.012 * cos(2 * beat - pi))),
                yaw=-5.0 * sin(beat), tilt=2.0, lean=3.0, roll=2.5 * sin(beat + 0.4), twist=9.0 * sin(beat),
                head=(-1.0, 4.0 * sin(beat)),
                feet=_gait(rig, phase, FRAMES["Walk"], WALK_SPEED_MM_PER_S, WALK_DUTY, 0.10))
    swing_l = cos(beat)
    swing_r = -cos(beat)
    x_l = _hand_x(rig, 0.242, 0.155, 0.060) + body.shift.x
    x_r = -_hand_x(rig, 0.235, 0.150, 0.055) + body.shift.x
    body.hands = {
        "l": Limb(Vector((x_l, (0.03 + 0.17 * swing_l) * s, (0.905 + 0.035 * max(0.0, -swing_l)) * s)),
                  Vector((0.45, 1.0, 0.1)).normalized(), 10.0, 0.3),
        "r": Limb(Vector((x_r, (-0.075 + 0.065 * swing_r) * s, (0.960 + 0.020 * max(0.0, -swing_r)) * s)),
                  Vector((-0.55, 0.85, -0.2)).normalized(), 0.0, 0.90,
                  weapon_rot=(28.0 + 4.0 * swing_r, -8.0, -14.0)),
    }
    return body


def run(rig, phase):
    s = rig.scale_body
    beat = tau * phase
    body = Body(shift=Vector((0.010 * sin(beat + 0.4), 0.0, -0.080 + 0.035 * cos(2 * beat - pi))),
                yaw=-7.0 * sin(beat), tilt=6.0, lean=12.0, roll=2.0 * sin(beat + 0.4), twist=14.0 * sin(beat),
                head=(-9.0, 3.0 * sin(beat)),
                feet=_gait(rig, phase, FRAMES["Run"], RUN_SPEED_MM_PER_S, RUN_DUTY, 0.26))
    swing_l = cos(beat)
    swing_r = -cos(beat)
    x_l = _hand_x(rig, 0.220, 0.140, 0.050) + body.shift.x
    x_r = -_hand_x(rig, 0.215, 0.140, 0.050) + body.shift.x
    body.hands = {
        "l": Limb(Vector((x_l, (-0.02 + 0.20 * swing_l) * s, (1.08 + 0.10 * max(0.0, -swing_l)) * s)),
                  Vector((0.35, 1.0, -0.35)).normalized(), 18.0, 0.65),
        "r": Limb(Vector((x_r, (-0.10 + 0.08 * swing_r) * s, (1.06 + 0.04 * max(0.0, -swing_r)) * s)),
                  Vector((-0.45, 0.85, -0.35)).normalized(), 0.0, 0.92,
                  weapon_rot=(22.0 + 5.0 * swing_r, -12.0, -12.0)),
    }
    return body


def hit(rig, frame):
    start = idle(rig, 0.0)
    flinch = Body(shift=Vector((0.0, 0.045, -0.03)), tilt=-6.0, lean=-10.0, roll=4.0, twist=-8.0, head=(-12.0, 10.0),
                  feet=_planted(rig), hands=_rest_arms(rig, sway=0.06, lift=0.10))
    flinch.hands = {side: Limb(limb.target + Vector((SIGN[side] * 0.03, -0.08, 0.10)), limb.pole, 20.0, 0.6)
                    for side, limb in flinch.hands.items()}
    return keyed(((0, start), (3, flinch), (FRAMES["Hit"], start)), frame)


def death(rig, frame):
    start = idle(rig, 0.0)
    ground = -rig.rest["pelvis"][0].z

    def lying(z, pitch, legs_y, arms):
        feet = {side: Limb(Vector((SIGN[side] * 0.16, legs_y, 0.07)), Vector((0.0, -0.3, 1.0)).normalized(), 30.0)
                for side in SIDES}
        hands = {side: Limb(Vector((SIGN[side] * arms[0], arms[1], arms[2])), Vector((SIGN[side], 0.0, 1.0)), 0.0,
                            0.2) for side in SIDES}
        return Body(shift=Vector((0.0, 0.06, z)), tilt=pitch, lean=-10.0, roll=6.0, head=(-20.0, 25.0),
                    feet=feet, hands=hands)

    buckle = Body(shift=Vector((0.0, 0.05, -0.30)), tilt=12.0, lean=22.0, head=(14.0, 0.0),
                  feet={side: Limb(rig.ankle(side) + Vector((0.0, -0.02, 0.0)), FORWARD.copy(), -10.0)
                        for side in SIDES},
                  hands={side: Limb(Vector((SIGN[side] * 0.25, -0.12, 0.62)), Vector((SIGN[side], 0.6, 0.0)), 10.0,
                                    0.5) for side in SIDES})
    fall = lying(ground + 0.26, -55.0, -0.55, (0.42, 0.10, 0.20))
    rest = lying(ground + 0.13, -86.0, -0.78, (0.46, 0.36, 0.05))
    return keyed(((0, start), (12, buckle), (26, fall), (38, rest), (FRAMES["Death"], rest)), frame)


# ---- mounted (seat space) --------------------------------------------------

def _seat_points(rig):
    """Seat-space landmarks of the saddle on raptor_forest, in this armature's space."""
    seat = rig.seat
    ground = seat.z - mounting.SEAT_HEIGHT_M
    rise = mounting.SADDLE_SEAT_M
    stirrups = {}
    for side in SIDES:
        s = SIGN[side]
        tread = seat + Vector((s * 0.365, STIRRUP["y"], -0.640 - rise))
        stirrups[side] = tread + Vector((-s * 0.008, 0.13, 0.072))
    horn = seat + Vector((0.0, HORN["y"], HORN["top"] + 0.015 - rise))
    cantle = seat + Vector((0.0, SEAT_ALONG[1] - 0.03, 0.03))
    return ground, stirrups, horn, cantle


def _beside(rig):
    """The shift that stands the body on the ground `MOUNT_SIDE_M` to the mount's left."""
    ground, *_ = _seat_points(rig)
    return Vector((mounting.MOUNT_SIDE_M, 0.0, ground))


def ride(rig, phase, gait_mode="idle"):
    """Stride-aligned seated riding poses: `idle`, `walk`, or `run` (MOTION04)."""
    _, stirrups, horn, _ = _seat_points(rig)
    beat = tau * phase
    if gait_mode == "run":
        bounce = max(0.0, sin(2 * beat - 0.55))
        shift = Vector((0.006 * sin(beat), -0.015 * sin(2 * beat), 0.024 * bounce - 0.007))
        lean = 19.0 + 3.4 * sin(2 * beat)
        roll = 2.6 * sin(beat)
        head = (-16.5 - 3.2 * sin(2 * beat), -1.8 * sin(beat))
        arm_bob = 0.017 * sin(2 * beat)
        w_pitch = 26.0 + 4.5 * sin(2 * beat)
    elif gait_mode == "walk":
        sway = sin(beat)
        step_bob = sin(2 * beat - 0.35)
        shift = Vector((0.008 * sway, -0.007 * step_bob, 0.010 * step_bob))
        lean = 10.5 + 1.8 * step_bob
        roll = 2.2 * sway
        head = (-8.5 - 1.4 * step_bob, 3.0 * sway)
        arm_bob = 0.010 * step_bob
        w_pitch = 24.0 + 2.2 * step_bob
    else:
        shift = Vector((0.0, 0.0, 0.004 * sin(2 * beat)))
        lean = 6.0 + 1.2 * sin(beat)
        roll = 0.6 * sin(beat)
        head = (-4.0 - 1.0 * sin(beat), 6.0 * sin(beat + 0.5))
        arm_bob = 0.006 * sin(beat)
        w_pitch = 24.0
    feet = {side: Limb(stirrups[side].copy(), Vector((SIGN[side] * 0.78, -0.62, 0.0)).normalized(), 4.0, 0.0)
            for side in SIDES}
    # Left hand grips saddle horn/reins; right hand holds weapon at low-ready clear of neck.
    right_hip = rig.seat + Vector((-0.24, -0.15, 0.17 + arm_bob))
    hands = {
        "l": Limb(horn + Vector((0.018, 0.015, 0.022)), Vector((0.62, 0.58, -0.52)).normalized(), 18.0, 1.0),
        "r": Limb(right_hip, Vector((-0.75, 0.60, -0.30)).normalized(), 0.0, 0.92,
                  weapon_rot=(w_pitch, -10.0, -18.0)),
    }
    return Body(shift=shift, tilt=8.0, lean=lean, roll=roll, head=head, feet=feet, hands=hands)


# ---- Besta Tupi ranged combat clips (ADR-0028: on-foot and mounted) --------

def _weapon_forend(grip, rot_deg, along_y=-0.245, lift_z=-0.034):
    """World point beneath the weapon forend so the left palm cradles without piercing wood."""
    pitch_deg, roll_deg, yaw_deg = rot_deg
    rot = (Quaternion(UP, radians(yaw_deg))
           @ Quaternion(ACROSS, radians(pitch_deg))
           @ Quaternion(FORWARD, radians(roll_deg)))
    return grip + rot @ Vector((0.022, along_y, lift_z))


def _aim_feet(rig):
    """Braced shooting stance: left foot forward, right foot anchored slightly back."""
    s = rig.scale_body
    return {
        "l": Limb(rig.ankle("l") + Vector((0.035, -0.11, 0.0)) * s, FORWARD.copy(), 0.0, 0.0),
        "r": Limb(rig.ankle("r") + Vector((-0.045, 0.12, 0.0)) * s, Vector((-0.2, -0.98, 0.0)).normalized(), 0.0, 0.0),
    }


def _ride_feet(rig):
    _, stirrups, _, _ = _seat_points(rig)
    return {side: Limb(stirrups[side].copy(), Vector((SIGN[side] * 0.75, -0.66, 0.0)).normalized(), 4.0, 0.0)
            for side in SIDES}


def aim(rig, phase):
    """On-foot braced carbine-crossbow aim loop: stock shouldered, left hand cradling forend."""
    s = rig.scale_body
    breath = sin(tau * phase)
    w_rot = (-0.5 * breath, 0.0, 0.0)
    grip = Vector((-0.140, -0.220, 1.355 + 0.004 * breath)) * s
    forend = _weapon_forend(grip, w_rot, along_y=-0.255 * s, lift_z=-0.048 * s)
    return Body(
        shift=Vector((0.0, 0.010, -0.032 + 0.003 * breath)) * s,
        yaw=-14.0, tilt=3.0, lean=7.0 - 0.6 * breath, roll=0.0, twist=-14.0,
        head=(-4.0, 26.0),
        feet=_aim_feet(rig),
        hands={
            "r": Limb(grip, Vector((-0.78, 0.55, -0.30)).normalized(), 0.0, 0.94, weapon_rot=w_rot),
            "l": Limb(forend, Vector((0.45, 0.35, -0.82)).normalized(), 12.0, 0.72),
        },
    )


def shoot(rig, frame):
    """On-foot refined shooting: anticipation -> snap release -> damped recoil -> sight recovery (MOTION07)."""
    s = rig.scale_body
    ready = aim(rig, 0.0)

    def shot_pose(shift_v, yaw_v, tilt_v, lean_v, roll_v, twist_v, head_v, grip_v, w_rot, curl_r=0.98):
        forend = _weapon_forend(grip_v, w_rot, along_y=-0.255 * s, lift_z=-0.046 * s)
        return Body(
            shift=shift_v * s, yaw=yaw_v, tilt=tilt_v, lean=lean_v, roll=roll_v, twist=twist_v,
            head=head_v, feet=_aim_feet(rig),
            hands={
                "r": Limb(grip_v, Vector((-0.80, 0.52, -0.28)).normalized(), 0.0, curl_r, weapon_rot=w_rot),
                "l": Limb(forend, Vector((0.46, 0.34, -0.82)).normalized(), 13.0, 0.78),
            },
        )

    # Frame 1: crisp trigger squeeze & shoulder pocket brace right at release.
    release = shot_pose(
        Vector((0.0, 0.024, -0.035)), -15.2, 0.5, 4.2, -1.0, -18.5, (-5.5, 29.0),
        Vector((-0.141, -0.188, 1.368)) * s, (-6.2, -0.6, -1.4), 1.0,
    )
    # Frame 3: peak shoulder impulse, crisp muzzle climb (+10.5 deg) & right-shoulder kickback.
    peak = shot_pose(
        Vector((0.005, 0.044, -0.038)), -16.8, -1.8, -0.4, -2.2, -24.5, (-7.2, 33.5),
        Vector((-0.145, -0.158, 1.384)) * s, (-11.0, -1.4, -2.5), 1.0,
    )
    # Frame 6: damped shoulder absorption as elbows resist kick.
    damp = shot_pose(
        Vector((0.002, 0.026, -0.035)), -15.0, 1.2, 4.5, -0.8, -17.5, (-5.0, 28.0),
        Vector((-0.142, -0.194, 1.364)) * s, (-4.2, -0.4, -0.8), 0.96,
    )
    # Frame 11: subtle downward muzzle re-acquisition overshoot.
    settle = shot_pose(
        Vector((0.0, 0.005, -0.033)), -13.2, 3.6, 8.6, 0.4, -12.2, (-3.4, 24.5),
        Vector((-0.140, -0.228, 1.347)) * s, (2.2, 0.2, 0.5), 0.94,
    )
    return keyed(
        ((0, ready), (1, release), (3, peak), (6, damp), (11, settle), (FRAMES["Shoot"], ready)),
        frame,
    )


def _reload_sequence(rig, ready, feet, base_z, seat_mode=False):
    """Shared reload choreography: tilt weapon across chest -> hook bowstring ->
    pull string to lock -> draw fresh bolt from hip quiver -> seat bolt on rail -> aim.
    """
    s = rig.scale_body
    tilt_rot = (22.0, -26.0, 32.0)
    tilt_grip = Vector((-0.095, -0.245, base_z)) * s
    r_hold = Limb(tilt_grip, Vector((-0.75, 0.58, -0.32)).normalized(), 0.0, 0.95, weapon_rot=tilt_rot)
    l_pole = Vector((0.60, 0.45, -0.66)).normalized()
    yaw_base = 0.0 if seat_mode else -8.0

    def pose(shift, lean, twist, head, l_target, l_curl, w_rot=tilt_rot, grip=tilt_grip):
        return Body(
            shift=shift, yaw=yaw_base, tilt=8.0 if seat_mode else 4.0, lean=lean, roll=0.0, twist=twist,
            head=head, feet=feet,
            hands={
                "r": Limb(grip, r_hold.pole, 0.0, 0.95, weapon_rot=w_rot),
                "l": Limb(l_target, l_pole, 14.0, l_curl),
            },
        )

    shift0 = Vector((0.0, 0.0, 0.0)) if seat_mode else Vector((0.0, 0.015, -0.025)) * s
    lower = pose(shift0, 12.0, -4.0, (12.0, 8.0),
                 _weapon_forend(tilt_grip, tilt_rot, along_y=-0.24 * s, lift_z=0.01 * s), 0.75)
    grab_string = pose(shift0 + Vector((0.0, -0.010, -0.008)) * s, 16.0, -2.0, (15.0, 10.0),
                       _weapon_forend(tilt_grip, tilt_rot, along_y=-0.27 * s, lift_z=0.055 * s), 0.95)
    pull_rot = (18.0, -24.0, 28.0)
    pull_grip = tilt_grip + Vector((0.010, -0.015, 0.015)) * s
    cocked = pose(shift0 + Vector((0.0, 0.018, 0.006)) * s, 9.0, -12.0, (10.0, 14.0),
                  _weapon_forend(pull_grip, pull_rot, along_y=-0.055 * s, lift_z=0.068 * s), 1.0,
                  w_rot=pull_rot, grip=pull_grip)
    quiver = pose(shift0, 10.0, 6.0, (8.0, -6.0),
                  Vector((0.23, 0.06, base_z - 0.12)) * s, 0.85)
    load_bolt = pose(shift0, 13.0, -6.0, (14.0, 10.0),
                     _weapon_forend(tilt_grip, tilt_rot, along_y=-0.20 * s, lift_z=0.075 * s), 0.65)
    return ((0, ready), (6, lower), (11, grab_string), (18, cocked), (22, quiver), (26, load_bolt),
            (FRAMES["Reload"], ready))


def reload(rig, frame):
    ready = aim(rig, 0.0)
    keys = _reload_sequence(rig, ready, _aim_feet(rig), base_z=1.18, seat_mode=False)
    return keyed(keys, frame)


def ride_aim(rig, phase):
    """Mounted Besta Tupi aim loop (matches reference sheet mounted shooter pose)."""
    breath = sin(tau * phase)
    w_rot = (-0.5 * breath, 0.0, 0.0)
    grip = rig.seat + Vector((-0.140, -0.235, 0.425 + 0.004 * breath))
    forend = _weapon_forend(grip, w_rot, along_y=-0.255, lift_z=-0.048)
    return Body(
        shift=Vector((0.0, 0.0, 0.004 * sin(2 * tau * phase))),
        yaw=0.0, tilt=8.0, lean=10.0 - 0.8 * breath, roll=0.0, twist=-14.0,
        head=(-6.0, 14.0),
        feet=_ride_feet(rig),
        hands={
            "r": Limb(grip, Vector((-0.78, 0.55, -0.30)).normalized(), 0.0, 0.94, weapon_rot=w_rot),
            "l": Limb(forend, Vector((0.45, 0.35, -0.82)).normalized(), 12.0, 0.72),
        },
    )


def ride_shoot(rig, frame):
    """Mounted refined shooting: crisp shoulder recoil & smooth re-acquisition while firmly seated (MOTION07)."""
    ready = ride_aim(rig, 0.0)

    def shot_pose(shift_v, tilt_v, lean_v, roll_v, twist_v, head_v, grip_off, w_rot, curl_r=0.98):
        grip = rig.seat + grip_off
        forend = _weapon_forend(grip, w_rot, along_y=-0.255, lift_z=-0.046)
        return Body(
            shift=shift_v, yaw=0.0, tilt=tilt_v, lean=lean_v, roll=roll_v, twist=twist_v,
            head=head_v, feet=_ride_feet(rig),
            hands={
                "r": Limb(grip, Vector((-0.80, 0.52, -0.28)).normalized(), 0.0, curl_r, weapon_rot=w_rot),
                "l": Limb(forend, Vector((0.46, 0.34, -0.82)).normalized(), 13.0, 0.78),
            },
        )

    release = shot_pose(
        Vector((0.0, 0.012, 0.001)), 7.0, 7.2, -1.0, -18.5, (-7.2, 17.5),
        Vector((-0.141, -0.205, 0.436)), (-6.0, -0.6, -1.3), 1.0,
    )
    peak = shot_pose(
        Vector((0.005, 0.028, 0.004)), 5.5, 2.8, -2.4, -24.5, (-9.0, 21.5),
        Vector((-0.145, -0.174, 0.452)), (-10.8, -1.4, -2.4), 1.0,
    )
    damp = shot_pose(
        Vector((0.002, 0.014, 0.002)), 6.8, 7.5, -0.8, -17.5, (-7.0, 16.5),
        Vector((-0.142, -0.212, 0.432)), (-4.0, -0.4, -0.7), 0.96,
    )
    settle = shot_pose(
        Vector((0.0, -0.004, 0.0)), 8.2, 11.8, 0.5, -12.2, (-5.0, 12.2),
        Vector((-0.140, -0.242, 0.417)), (2.2, 0.2, 0.5), 0.94,
    )
    return keyed(
        ((0, ready), (1, release), (3, peak), (6, damp), (11, settle), (FRAMES["RideShoot"], ready)),
        frame,
    )


def ride_reload(rig, frame):
    ready = ride_aim(rig, 0.0)
    keys = _reload_sequence(rig, ready, _ride_feet(rig), base_z=(rig.seat.z + 0.27) / rig.scale_body, seat_mode=True)
    return keyed(keys, frame)


def _mount_keys(rig):
    ground, stirrups, horn, cantle = _seat_points(rig)
    beside = _beside(rig)
    standing = idle(rig, 0.0, beside)
    seated = ride(rig, 0.0)
    ankle_z = ground + rig.ankle("l").z
    right_down = Vector((beside.x - 0.10, 0.02, ankle_z))
    left_stirrup = stirrups["l"] + Vector((0.12, -0.10, 0.0))
    grip_l = Limb(horn + Vector((0.04, 0.05, 0.03)), Vector((0.6, 0.6, -0.4)).normalized(), 18.0, 1.0)
    grip_r = Limb(cantle + Vector((0.05, 0.0, 0.05)), Vector((0.2, 1.0, -0.4)).normalized(), 12.0, 0.9)
    step = Body(shift=Vector((0.66, 0.02, ground - 0.02)), yaw=-60.0, tilt=4.0, lean=8.0, head=(6.0, -15.0),
                feet={"l": Limb(Vector((0.60, 0.06, ground + 0.32)), Vector((-0.6, -0.8, 0.2)).normalized(), 10.0),
                      "r": Limb(right_down, Vector((-0.3, -1.0, 0.0)).normalized())},
                hands={"l": grip_l, "r": grip_r})
    foot_in = Body(shift=Vector((0.60, 0.04, ground - 0.07)), yaw=-80.0, tilt=10.0, lean=18.0, head=(8.0, -10.0),
                   feet={"l": Limb(left_stirrup, Vector((-0.4, -0.9, 0.3)).normalized(), 6.0),
                         "r": Limb(right_down, Vector((-0.3, -1.0, 0.0)).normalized(), -10.0)},
                   hands={"l": grip_l, "r": grip_r})
    rise = Body(shift=Vector((0.40, 0.05, ground + 0.62)), yaw=-70.0, tilt=12.0, lean=22.0, head=(10.0, -12.0),
                feet={"l": Limb(left_stirrup, Vector((-0.6, -0.8, 0.0)).normalized(), 2.0),
                      "r": Limb(Vector((0.42, 0.40, ground + 0.75)), Vector((0.2, -0.3, 1.0)).normalized(), -30.0)},
                hands={"l": grip_l, "r": grip_r})
    over = Body(shift=Vector((0.20, 0.04, 0.08)), yaw=-40.0, tilt=10.0, lean=18.0, head=(6.0, -8.0),
                feet={"l": Limb(stirrups["l"] + Vector((0.05, -0.06, 0.0)), Vector((-0.7, -0.7, 0.0)).normalized()),
                      "r": Limb(rig.seat + Vector((0.02, 0.48, 0.30)), Vector((0.0, -0.2, 1.0)).normalized(), -30.0)},
                hands={"l": grip_l, "r": grip_r})
    settle = Body(shift=Vector((0.05, 0.01, 0.03)), yaw=-12.0, tilt=9.0, lean=10.0, head=(-2.0, -4.0),
                  feet={"l": Limb(stirrups["l"].copy(), Vector((0.75, -0.66, 0.0)).normalized(), 4.0),
                        "r": Limb(stirrups["r"] + Vector((-0.05, 0.03, 0.10)), Vector((-0.75, -0.66, 0.0)).normalized(),
                                  0.0)},
                  hands={"l": grip_l, "r": grip_r})
    return standing, step, foot_in, rise, over, settle, seated


def mount(rig, frame):
    standing, step, foot_in, rise, over, settle, seated = _mount_keys(rig)
    return keyed(((0, standing), (8, step), (15, foot_in), (23, rise), (29, over), (35, settle),
                  (FRAMES["Mount"], seated)), frame)


def dismount(rig, frame):
    standing, step, foot_in, rise, over, settle, seated = _mount_keys(rig)
    ground = _seat_points(rig)[0]
    # Off on the left: the right leg swings back over, steps down, then the left leaves the stirrup.
    down = Body(shift=Vector((0.64, 0.03, ground - 0.03)), yaw=-70.0, tilt=6.0, lean=10.0, head=(4.0, -10.0),
                feet={"l": foot_in.feet["l"], "r": Limb(Vector((0.70, 0.12, ground + rig.ankle("r").z)),
                                                        Vector((-0.3, -1.0, 0.0)).normalized())},
                hands=foot_in.hands)
    clear = Body(shift=Vector((0.78, 0.02, ground - 0.01)), yaw=-30.0, tilt=3.0, lean=4.0, head=(0.0, -6.0),
                 feet={"l": Limb(Vector((0.90, 0.02, ground + 0.16)), FORWARD.copy(), 8.0),
                       "r": down.feet["r"]},
                 hands={side: Limb(limb.target + Vector((0.20, 0.0, -0.10)), limb.pole, 6.0, 0.4)
                        for side, limb in step.hands.items()})
    return keyed(((0, seated), (6, settle), (12, over), (17, rise), (23, down), (28, clear),
                  (FRAMES["Dismount"], standing)), frame)


CLIP_POSES = {
    "Idle": lambda rig, index, count: idle(rig, index / count),
    "Walk": lambda rig, index, count: walk(rig, index / count),
    "Run": lambda rig, index, count: run(rig, index / count),
    "Hit": lambda rig, index, count: hit(rig, index),
    "Death": lambda rig, index, count: death(rig, index),
    "Mount": lambda rig, index, count: mount(rig, index),
    "Dismount": lambda rig, index, count: dismount(rig, index),
    "RideIdle": lambda rig, index, count: ride(rig, index / count, "idle"),
    "RideWalk": lambda rig, index, count: ride(rig, index / count, "walk"),
    "RideRun": lambda rig, index, count: ride(rig, index / count, "run"),
    "Aim": lambda rig, index, count: aim(rig, index / count),
    "Shoot": lambda rig, index, count: shoot(rig, index),
    "Reload": lambda rig, index, count: reload(rig, index),
    "RideAim": lambda rig, index, count: ride_aim(rig, index / count),
    "RideShoot": lambda rig, index, count: ride_shoot(rig, index),
    "RideReload": lambda rig, index, count: ride_reload(rig, index),
}


def bake(armature, rest, seat, scale, survivor=False):
    """Sample every clip at 30 Hz into its own action and NLA strip."""
    rig = Rig(armature, rest, seat, scale, survivor)
    state = armature.animation_data_create()
    loop_clips = ("Idle", "Walk", "Run", "RideIdle", "RideWalk", "RideRun", "Aim", "RideAim")
    for clip, count in FRAMES.items():
        action = bpy.data.actions.new(clip)
        state.action = action
        state.use_nla = False
        for index in range(count + 1):
            sample = index % count if clip in loop_clips else index
            rig.apply(CLIP_POSES[clip](rig, sample, count), clip, sample / count)
            for bone in rig.bones:
                if bone.name != "root":
                    bone.keyframe_insert("rotation_quaternion", frame=index + 1, group=bone.name)
            rig.bones["pelvis"].keyframe_insert("location", frame=index + 1, group="pelvis")
        track = state.nla_tracks.new()
        track.name = clip
        strip = track.strips.new(clip, 1, action)
        strip.name = clip
        if strip.action_slot is None and strip.action_suitable_slots:
            strip.action_slot = strip.action_suitable_slots[0]
        state.action = None
    for bone in rig.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    state.use_nla = True
    bpy.context.view_layer.update()
