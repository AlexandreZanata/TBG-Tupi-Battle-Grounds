"""In-place clips for the small ground fauna (ENV12): Idle, Walk, Run, Look, Sniff and Hop.

Feet are placed by two-bone IK on armature-space targets, so the trunk can
bob, roll and undulate while planted feet stay put. Walk and run are
stride-matched: a stance foot slides back at the template's ground speed,
which is the speed the client moves the root. A hop keeps planted feet
sliding at that speed too, while the body lags behind the root on the
ground and catches up in the air (`hop_track`), so the body's own path reads
as a jump instead of a glide. Every clip is periodic in its phase.
"""

from math import cos, pi, radians, sin, tau

from mathutils import Quaternion, Vector

from generators.ambient_fauna_family import GROUND_MM_PER_S

from .bird_motion import ease, keys, pulse
from .rig import ACROSS, FORWARD, UP
from .tetrapod import chains

LIMBS = (("front", "l"), ("front", "r"), ("hind", "l"), ("hind", "r"))
GRAVITY = 9.81


def footfall(q, duty, stride, lift, roll=0.0):
    """Foot offset and heel roll at gait phase q: stance slides back by `stride`, swing arcs forward."""
    q %= 1.0
    if q < duty:
        s = q / duty
        return Vector((0.0, stride * (s - 0.5), 0.0)), roll * ease((s - 0.7) / 0.3)
    s = (q - duty) / (1.0 - duty)
    return Vector((0.0, stride * (0.5 - ease(s)), lift * sin(pi * s))), roll * (1.0 - ease(s / 0.45))


def hop_track(t, land, takeoff, distance, lag):
    """(pelvis forward, planted-foot y, air fraction or None) for one hop per loop.

    Contact runs from `land` to `takeoff` (wrapping through 0). Planted feet
    slide back at the root speed; the pelvis gives back `lag` of that motion
    on the ground and makes it up in the air. Both curves have zero mean.
    """
    contact = (takeoff - land) % 1.0
    s = (t - land) % 1.0
    half = distance * contact * 0.5
    if s <= contact:
        return lag * (half - distance * s), -half + distance * s, None
    a = (s - contact) / (1.0 - contact)
    e = ease(a)
    return lag * (-half + 2.0 * half * e), half - 2.0 * half * e, a


class Tetra:
    """Pose helpers for one frame of a small tetrapod (reference-space amounts, scaled here)."""

    def __init__(self, pose, sp, rest, scale, parents, max_lateral_deg=None):
        self.p = pose
        self.sp = sp
        self.rest = rest
        self.s = scale
        self.chain = chains(sp)
        self.neck = "neck" in parents
        self.tail_bones = [name for name in parents if name.startswith("tail_")]
        self.max_lateral_deg = max_lateral_deg

    def trunk(self, pitch=0.0, yaw=0.0, roll=0.0, lift=0.0, forward=0.0, side=0.0):
        """Pelvis: pitch < 0 raises the nose; translation in meters (reference size)."""
        self.p.turn("pelvis", UP, yaw)
        self.p.turn("pelvis", ACROSS, pitch)
        self.p.turn("pelvis", FORWARD, roll)
        self.p.move("pelvis", Vector((side, -forward, lift)) * self.s)

    def spine(self, yaw=0.0, pitch=0.0, arch=0.0, roll=0.0):
        """Shoulder girdle yaw and pitch relative to the pelvis; `arch` > 0 humps the back."""
        self.p.turn("spine_01", UP, yaw * 0.5)
        self.p.turn("spine_02", UP, yaw * 0.5)
        self.p.turn("spine_01", ACROSS, pitch * 0.5 - arch)
        self.p.turn("spine_02", ACROSS, pitch * 0.5 + arch)
        self.p.turn("spine_02", FORWARD, roll)

    def head(self, pitch=0.0, yaw=0.0, roll=0.0):
        """pitch > 0 lowers the snout."""
        if self.neck:
            self.p.turn("neck", ACROSS, pitch * 0.45)
            self.p.turn("neck", UP, yaw * 0.45)
            pitch, yaw = pitch * 0.55, yaw * 0.55
        self.p.turn("head", UP, yaw)
        self.p.turn("head", ACROSS, pitch)
        self.p.turn("head", FORWARD, roll)

    def tail(self, phase=0.0, wave=0.0, lag=0.12, yaw=0.0, pitch=0.0, base=0.0):
        """A travelling side wave; `pitch` > 0 lifts the tail, `base` lifts only its first joint."""
        count = len(self.tail_bones)
        for index, name in enumerate(self.tail_bones):
            k = (index + 1) / count
            self.p.turn(name, UP, yaw / count + wave * (0.4 + k) * sin(tau * (phase - lag * index)))
            self.p.turn(name, ACROSS, pitch / count + (base if index == 0 else 0.0))

    def limb(self, kind, side, offset=None, roll=0.0, pole=None):
        """Plant a hand or foot: tip at rest + `offset`; `roll` > 0 lifts the heel about the tip."""
        names = [f"{name}_{side}" for name in self.chain[kind]]
        tip = Vector(self.rest[names[-1]][1])
        joint = Vector(self.rest[names[1]][1])
        contact = tip + (offset if offset is not None else Vector()) * self.s
        tilt = Quaternion(ACROSS, radians(roll))
        parent_rotation = self.p.two_bone(
            names[0],
            names[1],
            contact + tilt @ (joint - tip),
            pole,
            max_lateral_deg=self.max_lateral_deg,
        )
        for name in names[2:]:
            wanted = tilt @ self.p.rest_rotation(name)
            self.p.orient(name, parent_rotation, wanted)
            parent_rotation = wanted

    def stand(self, offsets=None, rolls=None):
        offsets, rolls = offsets or {}, rolls or {}
        for limb in LIMBS:
            self.limb(*limb, offset=offsets.get(limb), roll=rolls.get(limb, 0.0))

    def follow(self, kind, side, pitch, lift=0.0, forward=0.0):
        """Offset that carries a lifted hand or foot with a trunk pitched about the hip."""
        names = [f"{name}_{side}" for name in self.chain[kind]]
        tip = Vector(self.rest[names[-1]][1]) / self.s
        hip = Vector(self.sp["midline"]["hip"])
        moved = hip + Quaternion(ACROSS, radians(pitch)) @ (tip - hip) + Vector((0.0, -forward, lift))
        return moved - tip


class Library:
    """Shared clip machinery; species subclasses define the six clips."""

    def __init__(self, sp, rest, scale, parents, key):
        self.sp, self.rest, self.scale, self.parents = sp, rest, scale, parents
        self.fps = sp["fps"]
        self.speed = {state: mm / 1000.0 for state, mm in GROUND_MM_PER_S[key].items()}
        self.hip = sp["midline"]["hip"][2]

    MAX_LATERAL_DEG = None

    def body(self, pose):
        return Tetra(pose, self.sp, self.rest, self.scale, self.parents, max_lateral_deg=self.MAX_LATERAL_DEG)

    def frames(self, seconds):
        return max(2, int(round(seconds * self.fps)))

    def distance(self, state, frames):
        """Reference-space ground distance the root covers over `frames` at the state's speed."""
        return self.speed[state] * frames / self.fps / self.scale

    def air_height(self, air_frames):
        """Ballistic apex for an airborne time (reference space)."""
        seconds = air_frames / self.fps
        return GRAVITY * seconds * seconds / 8.0 / self.scale

    def gait(self, b, q, touchdown, duty, stride, lift, roll=0.0):
        offsets, rolls = {}, {}
        for limb, start in touchdown.items():
            offsets[limb], rolls[limb] = footfall(q - start, duty, stride, lift, roll)
        b.stand(offsets, rolls)

    def clips(self):
        table = {"Idle": self.idle, "Walk": self.walk, "Run": self.run, "Look": self.look, "Sniff": self.sniff,
                 "Hop": self.hop}
        return {name: build() for name, build in table.items()}


LATERAL = {("hind", "l"): 0.0, ("front", "l"): 0.25, ("hind", "r"): 0.5, ("front", "r"): 0.75}
TROT = {("hind", "l"): 0.0, ("front", "r"): 0.0, ("hind", "r"): 0.5, ("front", "l"): 0.5}
HALF_BOUND = {("hind", "l"): 0.0, ("hind", "r"): 0.06, ("front", "l"): 0.42, ("front", "r"): 0.52}


class MammalClips(Library):
    """Eomaia: quick, nervous shrew-like motion; rears up to look, nose down to sniff."""

    MAX_LATERAL_DEG = 6.0

    def idle(self):
        count = self.frames(3.2)
        look = ((0.0, (0.0, 0.0)), (0.14, (0.0, 0.0)), (0.24, (24.0, -8.0)), (0.44, (24.0, -8.0)),
                (0.54, (-16.0, 3.0)), (0.74, (-16.0, 3.0)), (0.86, (0.0, 0.0)), (1.0, (0.0, 0.0)))

        def pose(p, t, _f):
            b = self.body(p)
            breath = sin(tau * 8 * t)
            b.trunk(pitch=-2.0, lift=0.010 * self.hip * breath)
            b.spine(arch=0.8 * breath)
            yaw, pitch = keys(look, t)
            b.head(yaw=yaw, pitch=pitch + 1.6 * sin(tau * 24 * t))
            b.tail(phase=t, wave=3.0, pitch=6.0)
            b.stand()

        return count, True, pose

    def walk(self):
        count = self.frames(0.36)
        duty = 0.62
        stride = self.distance("walk", count) * duty

        def pose(p, t, _f):
            b = self.body(p)
            b.trunk(pitch=-1.0, roll=2.5 * sin(tau * t), lift=0.03 * self.hip * cos(2 * tau * t))
            b.spine(yaw=5.0 * sin(tau * t), arch=1.0)
            b.head(yaw=-3.0 * sin(tau * t), pitch=2.0 + 1.5 * cos(2 * tau * t))
            b.tail(phase=t, wave=5.0, pitch=8.0)
            self.gait(b, t, LATERAL, duty, stride, 0.0045)

        return count, True, pose

    def run(self):
        cycle = 11
        count = 2 * cycle
        duty = 0.30
        stride = self.distance("run", cycle) * duty

        def pose(p, t, _f):
            q = (2.0 * t) % 1.0
            b = self.body(p)
            b.trunk(pitch=-4.0 * sin(tau * q), lift=0.06 * self.hip * (0.5 + 0.5 * cos(tau * (q - 0.72))))
            b.spine(arch=9.0 * cos(tau * (q - 0.95)))
            b.head(pitch=4.0 * sin(tau * q) - 4.0)
            b.tail(phase=q, wave=4.0, pitch=12.0 + 6.0 * sin(tau * q))
            self.gait(b, q, HALF_BOUND, duty, stride, 0.008, roll=25.0)

        return count, True, pose

    def hop(self):
        count = self.frames(0.42)
        land, takeoff = 0.62, 0.27
        distance = self.distance("hop", count)
        height = self.air_height(0.35 * count)

        def pose(p, t, _f):
            b = self.body(p)
            forward, foot_y, air = hop_track(t, land, takeoff, distance, 0.6)
            offsets, rolls = {}, {}
            if air is None:
                u = ((t - land) % 1.0) / ((takeoff - land) % 1.0)
                crouch = sin(pi * u)
                push = ease((u - 0.65) / 0.35)
                b.trunk(pitch=-8.0 * push + 3.0 * crouch, lift=-0.22 * self.hip * crouch + 0.10 * self.hip * push,
                        forward=forward)
                b.spine(arch=7.0 * crouch - 5.0 * push)
                b.head(pitch=-3.0 * crouch)
                for limb in LIMBS:
                    offsets[limb] = Vector((0.0, foot_y, 0.0))
                    rolls[limb] = 35.0 * push if limb[0] == "hind" else 15.0 * push
            else:
                lift = height * sin(pi * air) + 0.10 * self.hip * (1.0 - air)
                b.trunk(pitch=-8.0 * (1.0 - air) + 4.0 * air, lift=lift, forward=forward)
                b.spine(arch=-5.0 * (1.0 - ease(air / 0.5)) + 3.0 * ease((air - 0.5) / 0.5))
                b.head(pitch=2.0 * air)
                for limb in LIMBS:
                    reach = -0.010 * ease((air - 0.3) / 0.6) if limb[0] == "front" else 0.012 * (1.0 - ease(air / 0.6))
                    offsets[limb] = Vector((0.0, foot_y + reach, max(0.0, lift * 0.85) * (1.0 - ease((air - 0.75) / 0.25))))
                    rolls[limb] = (35.0 if limb[0] == "hind" else 15.0) * (1.0 - ease(air / 0.5))
            b.tail(phase=t, wave=3.0, pitch=10.0 + 10.0 * (air or 0.0))
            b.stand(offsets, rolls)

        return count, True, pose

    def look(self):
        count = self.frames(2.8)
        rear_keys = ((0.0, (0.0,)), (0.06, (0.0,)), (0.18, (1.0,)), (0.82, (1.0,)), (0.95, (0.0,)), (1.0, (0.0,)))
        look = ((0.0, (0.0,)), (0.24, (0.0,)), (0.34, (34.0,)), (0.48, (34.0,)), (0.58, (-30.0,)), (0.72, (-30.0,)),
                (0.8, (0.0,)), (1.0, (0.0,)))

        def pose(p, t, _f):
            b = self.body(p)
            rear = keys(rear_keys, t)[0]
            pitch = -32.0 * rear
            b.trunk(pitch=pitch, lift=0.05 * self.hip * rear)
            b.spine(pitch=-6.0 * rear, arch=-3.0 * rear)
            b.head(pitch=34.0 * rear + 2.0 * sin(tau * 20 * t), yaw=keys(look, t)[0])
            b.tail(phase=t, wave=2.0, base=40.0 * rear, pitch=6.0)
            offsets, rolls = {}, {}
            for side in ("l", "r"):
                tuck = Vector((0.0, 0.006, 0.010)) * rear
                offsets[("front", side)] = b.follow("front", side, pitch - 6.0 * rear, lift=0.05 * self.hip * rear) + tuck
                rolls[("front", side)] = -30.0 * rear
                rolls[("hind", side)] = -6.0 * rear
            b.stand(offsets, rolls)

        return count, True, pose

    def sniff(self):
        count = self.frames(2.2)
        down_keys = ((0.0, (0.0,)), (0.12, (1.0,)), (0.86, (1.0,)), (1.0, (0.0,)))

        def pose(p, t, _f):
            b = self.body(p)
            down = keys(down_keys, t)[0]
            b.trunk(pitch=4.0 * down, lift=-0.06 * self.hip * down, forward=0.002 * down)
            b.spine(pitch=8.0 * down, arch=2.0 * down)
            b.head(pitch=30.0 * down + 2.5 * sin(tau * 22 * t) * down, yaw=12.0 * sin(tau * t) * down)
            b.tail(phase=t, wave=3.0, pitch=6.0)
            b.stand()

        return count, True, pose


class LizardClips(Library):
    """Yabeinosaurus: sprawling trot with a standing wave of the trunk and a travelling tail wave."""

    def idle(self):
        count = self.frames(4.0)
        look = ((0.0, (0.0,)), (0.15, (0.0,)), (0.25, (16.0,)), (0.45, (16.0,)), (0.52, (-6.0,)), (0.8, (-6.0,)),
                (0.9, (0.0,)), (1.0, (0.0,)))

        def pose(p, t, _f):
            b = self.body(p)
            bob = pulse(t, 0.62, 0.06) + 0.7 * pulse(t, 0.72, 0.05)
            b.trunk(lift=0.012 * self.hip * sin(tau * 3 * t))
            b.spine(pitch=-7.0 * bob)
            b.head(yaw=keys(look, t)[0], pitch=-6.0 * bob)
            b.tail(phase=t, wave=2.0, lag=0.15)
            b.stand()

        return count, True, pose

    def _trot(self, b, q, amplitude, lift_body, tail_pitch, wave):
        sway = cos(tau * q)
        b.trunk(yaw=-amplitude * sway, lift=lift_body * self.hip, roll=2.0 * sin(tau * q))
        b.spine(yaw=2.0 * amplitude * sway)
        b.head(yaw=-amplitude * sway, pitch=-2.0)
        b.tail(phase=q, wave=wave, lag=0.14, yaw=amplitude * sway, pitch=tail_pitch)

    def walk(self):
        count = self.frames(0.6)
        duty = 0.65
        stride = self.distance("walk", count) * duty

        def pose(p, t, _f):
            b = self.body(p)
            self._trot(b, t, 9.0, 0.10, 0.0, 6.0)
            self.gait(b, t, TROT, duty, stride, 0.004, roll=20.0)

        return count, True, pose

    def run(self):
        cycle = 12
        count = 2 * cycle
        duty = 0.42
        stride = self.distance("run", cycle) * duty

        def pose(p, t, _f):
            q = (2.0 * t) % 1.0
            b = self.body(p)
            self._trot(b, q, 13.0, 0.28, 8.0, 8.0)
            self.gait(b, q, TROT, duty, stride, 0.007, roll=30.0)

        return count, True, pose

    def hop(self):
        count = self.frames(0.6)
        land, takeoff = 0.55, 0.30
        distance = self.distance("hop", count)
        height = self.air_height(0.25 * count)

        def pose(p, t, _f):
            b = self.body(p)
            forward, foot_y, air = hop_track(t, land, takeoff, distance, 0.75)
            offsets, rolls = {}, {}
            if air is None:
                u = ((t - land) % 1.0) / ((takeoff - land) % 1.0)
                crouch = sin(pi * u)
                push = ease((u - 0.7) / 0.3)
                b.trunk(pitch=-6.0 * push, lift=-0.25 * self.hip * crouch + 0.3 * self.hip * push, forward=forward)
                b.spine(pitch=-4.0 * push)
                b.head(pitch=-4.0 * push)
                for limb in LIMBS:
                    offsets[limb] = Vector((0.0, foot_y, 0.0))
                    rolls[limb] = 30.0 * push
            else:
                lift = height * sin(pi * air) + 0.3 * self.hip * (1.0 - air)
                b.trunk(pitch=-6.0 * (1.0 - air) + 3.0 * air, lift=lift, forward=forward)
                b.spine(pitch=-4.0 * (1.0 - air))
                b.head(pitch=-4.0 * (1.0 - air) + 2.0 * air)
                for limb in LIMBS:
                    reach = -0.008 * ease((air - 0.3) / 0.6) if limb[0] == "front" else 0.010 * (1.0 - ease(air / 0.6))
                    offsets[limb] = Vector((0.0, foot_y + reach, max(0.0, lift * 0.8) * (1.0 - ease((air - 0.75) / 0.25))))
                    rolls[limb] = 30.0 * (1.0 - ease(air / 0.5))
            b.tail(phase=t, wave=4.0, lag=0.14, pitch=6.0 * (air or 0.0))
            b.stand(offsets, rolls)

        return count, True, pose

    def look(self):
        count = self.frames(3.0)
        up_keys = ((0.0, (0.0,)), (0.1, (0.0,)), (0.24, (1.0,)), (0.8, (1.0,)), (0.94, (0.0,)), (1.0, (0.0,)))
        look = ((0.0, (0.0,)), (0.28, (0.0,)), (0.38, (30.0,)), (0.5, (30.0,)), (0.6, (-26.0,)), (0.72, (-26.0,)),
                (0.82, (0.0,)), (1.0, (0.0,)))

        def pose(p, t, _f):
            b = self.body(p)
            up = keys(up_keys, t)[0]
            b.trunk(pitch=-4.0 * up, lift=0.12 * self.hip * up)
            b.spine(pitch=-16.0 * up)
            b.head(pitch=8.0 * up, yaw=keys(look, t)[0])
            b.tail(phase=t, wave=2.5, lag=0.15, base=4.0 * up)
            b.stand()

        return count, True, pose

    def sniff(self):
        count = self.frames(2.4)
        down_keys = ((0.0, (0.0,)), (0.14, (1.0,)), (0.84, (1.0,)), (1.0, (0.0,)))

        def pose(p, t, _f):
            b = self.body(p)
            down = keys(down_keys, t)[0]
            flick = sum(pulse(t, center, 0.035) for center in (0.25, 0.42, 0.58, 0.74))
            b.trunk(lift=-0.05 * self.hip * down)
            b.spine(pitch=5.0 * down, yaw=6.0 * sin(tau * t) * down)
            b.head(pitch=16.0 * down - 7.0 * flick, yaw=12.0 * sin(tau * t) * down)
            b.tail(phase=t, wave=2.0, lag=0.15)
            b.stand()

        return count, True, pose


class FrogClips(Library):
    """Callobatrachus: sits, crawls, hops; the hop extends the long hind limbs and rolls the feet."""

    def idle(self):
        count = self.frames(3.0)
        turn = ((0.0, (0.0, 0.0)), (0.3, (0.0, 0.0)), (0.42, (5.0, -4.0)), (0.7, (5.0, -4.0)), (0.82, (0.0, 0.0)),
                (1.0, (0.0, 0.0)))

        def pose(p, t, _f):
            b = self.body(p)
            breath = sin(tau * 6 * t)
            yaw, pitch = keys(turn, t)
            b.trunk(yaw=yaw, lift=0.012 * self.hip * breath)
            b.spine(arch=1.2 * breath, pitch=pitch)
            b.head(pitch=-1.0 * breath)
            b.stand()

        return count, True, pose

    def walk(self):
        count = self.frames(1.2)
        duty = 0.75
        stride = self.distance("walk", count) * duty

        def pose(p, t, _f):
            b = self.body(p)
            b.trunk(yaw=4.0 * sin(tau * t), roll=3.0 * sin(tau * t), lift=0.10 * self.hip + 0.03 * self.hip * cos(2 * tau * t))
            b.spine(yaw=-5.0 * sin(tau * t), pitch=2.0)
            b.head(yaw=-2.0 * sin(tau * t))
            self.gait(b, t, LATERAL, duty, stride, 0.005, roll=10.0)

        return count, True, pose

    def _hop(self, state, seconds, land, takeoff, lag, extension):
        count = self.frames(seconds)
        distance = self.distance(state, count)
        air_share = 1.0 - (takeoff - land) % 1.0
        height = self.air_height(air_share * count)
        launch_lift = 0.55 * self.hip * extension

        def pose(p, t, _f):
            b = self.body(p)
            forward, foot_y, air = hop_track(t, land, takeoff, distance, lag)
            offsets, rolls = {}, {}
            if air is None:
                u = ((t - land) % 1.0) / ((takeoff - land) % 1.0)
                absorb = 1.0 - ease(u / 0.25)
                push = ease((u - 0.72) / 0.28)
                breath = 0.008 * self.hip * sin(tau * 2 * u) * (1.0 - absorb) * (1.0 - push)
                b.trunk(pitch=8.0 * absorb - 26.0 * extension * push,
                        lift=-0.22 * self.hip * absorb + launch_lift * push + breath, forward=forward)
                b.spine(arch=-2.0 * push)
                b.head(pitch=-4.0 * push)
                for limb in LIMBS:
                    hind = limb[0] == "hind"
                    rise = 0.0 if hind else 0.004 * ease((push - 0.5) / 0.5)
                    offsets[limb] = Vector((0.0, foot_y, rise))
                    rolls[limb] = 75.0 * extension * push if hind else 20.0 * push
            else:
                lift = height * sin(pi * air) + launch_lift * (1.0 - air) - 0.22 * self.hip * air
                b.trunk(pitch=-26.0 * extension * (1.0 - ease(air)) + 8.0 * ease(air), lift=lift, forward=forward)
                b.spine(arch=-2.0 * (1.0 - air))
                b.head(pitch=-4.0 * (1.0 - air))
                for limb in LIMBS:
                    hind = limb[0] == "hind"
                    stretch = 1.0 - ease((air - 0.25) / 0.55)
                    reach = 0.030 * extension * stretch if hind else -0.008 * ease((air - 0.35) / 0.5)
                    ground = 1.0 - ease((air - 0.7) / 0.3)
                    offsets[limb] = Vector((0.0, foot_y + reach, max(0.0, lift) * 0.9 * ground))
                    rolls[limb] = 75.0 * extension * stretch if hind else 20.0 * (1.0 - ease(air / 0.4))
            b.stand(offsets, rolls)

        return count, True, pose

    def run(self):
        return self._hop("run", 0.42, 0.55, 0.10, 0.7, 0.7)

    def hop(self):
        return self._hop("hop", 0.9, 0.45, 0.12, 0.9, 1.0)

    def look(self):
        count = self.frames(2.6)
        turn = ((0.0, (0.0, 0.0)), (0.12, (0.0, 1.0)), (0.3, (12.0, 1.0)), (0.5, (12.0, 1.0)), (0.66, (-10.0, 1.0)),
                (0.82, (-10.0, 1.0)), (0.92, (0.0, 0.4)), (1.0, (0.0, 0.0)))

        def pose(p, t, _f):
            b = self.body(p)
            yaw, up = keys(turn, t)
            b.trunk(yaw=yaw, pitch=-9.0 * up, lift=0.14 * self.hip * up)
            b.spine(pitch=-3.0 * up)
            b.head(pitch=5.0 * up)
            b.stand()

        return count, True, pose

    def sniff(self):
        count = self.frames(1.8)
        lunge_keys = ((0.0, (0.0, 0.0)), (0.22, (0.0, 1.0)), (0.36, (0.0, 1.0)), (0.44, (1.0, 0.4)), (0.52, (1.0, 0.2)),
                      (0.8, (0.0, 0.0)), (1.0, (0.0, 0.0)))

        def pose(p, t, _f):
            b = self.body(p)
            lunge, crouch = keys(lunge_keys, t)
            b.trunk(pitch=4.0 * lunge - 4.0 * crouch, lift=-0.12 * self.hip * crouch + 0.14 * self.hip * lunge,
                    forward=0.010 * lunge)
            b.spine(pitch=3.0 * lunge)
            b.head(pitch=4.0 * lunge)
            b.stand()

        return count, True, pose


LIBRARIES = {"eomaia": MammalClips, "yabeinosaurus": LizardClips, "callobatrachus": FrogClips}
