"""Clip library for the ambient birds (ENV11): perched, hopping and flying states, in place.

Wings are posed from a few readable controls per side: `fold` (spread 0 ->
folded 1, the anatomical Z-fold: humerus back, forearm forward-down, hand
back, with the secondaries and inner primaries fanning in), `elev` (stroke
elevation about the body's long axis), `sweep`, `pitch` (feathering),
`flex` (wrist and elbow bend of the upstroke) and `fan` (primary spread).
Each species flaps at its own frequency and amplitude; the flap waveform
gives the downstroke more time than the upstroke and draws a figure-eight
with sweep. Feet stay planted (two-bone IK) on the ground clips; the hop
moves the feet back during stance at the declared hop speed so they do not
slide when the client advances the root. The root never moves.
"""

from math import cos, pi, radians, sin, tau

import bpy
from mathutils import Matrix, Quaternion, Vector

from generators.ambient_fauna_family import BIRD_HOP_MM_PER_S

from .rig import ACROSS, FORWARD, UP, mirror


def ease(x):
    x = min(1.0, max(0.0, x))
    return x * x * (3.0 - 2.0 * x)


def keys(table, t):
    """Smooth interpolation through (time, value-tuple) keys."""
    if t <= table[0][0]:
        return table[0][1]
    for (t0, a), (t1, b) in zip(table, table[1:]):
        if t <= t1:
            k = ease((t - t0) / (t1 - t0))
            return tuple(x + (y - x) * k for x, y in zip(a, b))
    return table[-1][1]


def pulse(t, center, width):
    """A smooth bump of height 1 at `center` with half-width `width` (loop-safe when kept inside [0, 1])."""
    d = abs(t - center) / width
    return 0.0 if d >= 1.0 else 0.5 + 0.5 * cos(pi * d)


def _frame(span, dorsal):
    span = Vector(span).normalized()
    dorsal = Vector(dorsal)
    dorsal = (dorsal - span * dorsal.dot(span)).normalized()
    third = span.cross(dorsal)
    return Matrix((span, dorsal, third)).transposed()


# Folded-wing directions in body space for the left wing (span, dorsal) per segment.
FOLD = {
    "upperarm": ((0.22, 0.94, -0.26), (0.55, 0.15, 0.82)),
    "forearm": ((0.04, -0.98, -0.18), (0.97, 0.04, 0.24)),
    "hand": ((0.02, 0.96, -0.26), (0.96, -0.02, 0.28)),
}
FAN_FOLD_DEG = 52.0
LEG_BONES = ("thigh", "shin", "tarsus", "toes", "hallux")
SECONDARY_FOLD_DEG = 64.0  # how far each secondary swings back about its quill when the wing folds


def secondary_tuck(sp, rest, side):
    """Rest-space translation of the secondaries joint that swings the feather tips back by the fold angle.

    The quills stay on the forearm, so moving every tip by the same vector turns each feather about
    its own base (a shear) instead of rotating the whole row about one pivot, which would drag the
    outer quills off the arm.
    """
    head, tail = (Vector(point) for point in rest[f"forearm_{side}"])
    span = (tail - head).normalized()
    trailing = Vector((0.0, 0.0, 1.0)).cross(span).normalized()
    if trailing.y < 0.0:
        trailing = -trailing
    length = 0.5 * sum(sp["secondaries"]["length"])
    a = radians(SECONDARY_FOLD_DEG)
    return length * ((cos(a) - 1.0) * trailing - sin(a) * span)


class Bird:
    def __init__(self, pose, sp, rest, scale, parents):
        self.p = pose
        self.sp = sp
        self.rest = rest
        self.s = scale
        self.streamers = "streamer_l_01" in parents
        self.fan_tail = "rectrices_l" in parents
        self.secondaries = "secondaries_l" in parents
        self.fold_q = {}
        self.span = {}
        self.secondary_shift = {side: secondary_tuck(sp, rest, side) * scale for side in ("l", "r")} if self.secondaries else {}
        for side in ("l", "r"):
            m = mirror(side)
            for segment in ("upperarm", "forearm", "hand"):
                head, tail = rest[f"{segment}_{side}"]
                span_rest = (Vector(tail) - Vector(head)).normalized()
                self.span[(segment, side)] = span_rest
                rest_frame = _frame(span_rest, (0.0, 0.0, 1.0))
                span_t, dorsal_t = FOLD[segment]
                target = _frame((m * span_t[0], span_t[1], span_t[2]), (m * dorsal_t[0], dorsal_t[1], dorsal_t[2]))
                self.fold_q[(segment, side)] = (target @ rest_frame.transposed()).to_quaternion()

    # ------------------------------------------------------------ trunk, head, tail

    def body(self, pitch=0.0, yaw=0.0, roll=0.0, lift=0.0, forward=0.0):
        self.p.turn("pelvis", UP, yaw)
        self.p.turn("pelvis", ACROSS, pitch)
        self.p.turn("pelvis", FORWARD, roll)
        self.p.move("pelvis", Vector((0.0, -forward, lift)) * self.s)

    def spine(self, bend=0.0, twist=0.0):
        self.p.turn("spine_01", ACROSS, bend * 0.5)
        self.p.turn("spine_02", ACROSS, bend * 0.5)
        self.p.turn("spine_02", UP, twist)

    def neck(self, pitch=0.0, yaw=0.0, roll=0.0, tuck=0.0):
        """`tuck` > 0 draws the head down into the shoulders (S-curve), < 0 stretches the neck up."""
        self.p.turn("neck_01", ACROSS, pitch * 0.5 - 28.0 * tuck)
        self.p.turn("neck_02", ACROSS, pitch * 0.5 + 34.0 * tuck)
        self.p.turn("neck_01", UP, yaw * 0.35)
        self.p.turn("neck_02", UP, yaw * 0.40)
        self.p.turn("neck_02", FORWARD, roll * 0.3)

    def head(self, pitch=0.0, yaw=0.0, roll=0.0):
        self.p.turn("head", UP, yaw)
        self.p.turn("head", ACROSS, pitch)
        self.p.turn("head", FORWARD, roll)

    def tail(self, pitch=0.0, yaw=0.0, spread=0.0):
        self.p.turn("tail_01", ACROSS, pitch * 0.4)
        self.p.turn("tail_02", ACROSS, pitch * 0.6)
        self.p.turn("tail_01", UP, yaw * 0.5)
        self.p.turn("tail_02", UP, yaw * 0.5)
        if self.fan_tail:
            self.p.turn("rectrices_l", UP, spread)
            self.p.turn("rectrices_r", UP, -spread)

    def ribbons(self, phase, amplitude=8.0, droop=0.0, lag=0.22):
        """Ribbon rectrices: a travelling wave with a phase lag down the feather."""
        if not self.streamers:
            return
        for side in ("l", "r"):
            m = mirror(side)
            offset = 0.0 if side == "l" else 0.07
            for index, bone in enumerate((f"streamer_{side}_01", f"streamer_{side}_02")):
                wave = sin(tau * (phase - lag * (index + 1) - offset))
                self.p.turn(bone, ACROSS, -droop * (0.4 + 0.6 * index) + amplitude * (0.6 + 0.6 * index) * wave)
                self.p.turn(bone, UP, m * 0.35 * amplitude * (0.5 + index) * sin(tau * (phase - 0.3 - lag * index)))

    # ------------------------------------------------------------ wings

    def wing(self, side, fold=1.0, elev=0.0, sweep=0.0, pitch=0.0, flex=0.0, fan=0.0, twist_tip=0.0):
        m = mirror(side)
        stroke = Quaternion(UP, radians(m * sweep)) @ Quaternion(FORWARD, radians(m * elev))
        totals = {}
        for index, segment in enumerate(("upperarm", "forearm", "hand")):
            folded = Quaternion().slerp(self.fold_q[(segment, side)], fold)
            feather = pitch * (0.35, 0.7, 1.0)[index] + (twist_tip if segment == "hand" else 0.0)
            twist = Quaternion(self.span[(segment, side)], radians(-m * feather * (1.0 - fold)))
            totals[segment] = stroke @ folded @ twist
        self.p.rotate(f"upperarm_{side}", totals["upperarm"])
        self.p.rotate(f"forearm_{side}", totals["upperarm"].inverted() @ totals["forearm"])
        self.p.rotate(f"hand_{side}", totals["forearm"].inverted() @ totals["hand"])
        if flex:
            self.p.turn(f"upperarm_{side}", UP, m * 8.0 * flex)
            self.p.turn(f"forearm_{side}", UP, -m * 38.0 * flex)
            self.p.turn(f"hand_{side}", UP, m * 58.0 * flex)
        close = FAN_FOLD_DEG * fold + 18.0 * flex - fan
        self.p.turn(f"fan_{side}", UP, -m * close)
        if self.secondaries and fold:
            self.p.move(f"secondaries_{side}", self.secondary_shift[side] * fold)

    def wings(self, **controls):
        for side in ("l", "r"):
            self.wing(side, **controls)

    # ------------------------------------------------------------ legs

    def stand(self, crouch=0.0, offsets=None, toe_curl=0.0):
        """Plant both feet (balls at rest + offset) with the tarsus pitched back by `crouch` degrees."""
        bpy.context.view_layer.update()
        for side in ("l", "r"):
            ankle_rest, ball_rest = (Vector(point) for point in self.rest[f"tarsus_{side}"])
            ball = ball_rest + (offsets[side] if offsets else Vector())
            tilt = Quaternion(ACROSS, radians(-crouch))
            ankle = ball + tilt @ (ankle_rest - ball_rest)
            shin_rotation = self.p.two_bone(f"thigh_{side}", f"shin_{side}", ankle, max_lateral_deg=3.0)
            tarsus_rotation = tilt @ self.p.rest_rotation(f"tarsus_{side}")
            self.p.orient(f"tarsus_{side}", shin_rotation, tarsus_rotation)
            curl = Quaternion(ACROSS, radians(toe_curl))
            self.p.orient(f"toes_{side}", tarsus_rotation, curl @ self.p.rest_rotation(f"toes_{side}"))
            self.p.orient(f"hallux_{side}", tarsus_rotation,
                          Quaternion(ACROSS, radians(-toe_curl)) @ self.p.rest_rotation(f"hallux_{side}"))

    def legs(self, weight, crouch=0.0, offsets=None, toe_curl=0.0, tuck=1.0, reach=0.0):
        """Blend the planted stance (weight 1) with the flight tuck (weight 0) bone by bone."""
        if weight >= 1.0:
            self.stand(crouch, offsets, toe_curl)
            return
        if weight <= 0.0:
            self.tuck(tuck, reach)
            return
        names = [f"{bone}_{side}" for side in ("l", "r") for bone in LEG_BONES]
        self.tuck(tuck, reach)
        folded = {name: self.p.bones[name].rotation_quaternion.copy() for name in names}
        for name in names:
            self.p.bones[name].rotation_quaternion = Quaternion()
        self.stand(crouch, offsets, toe_curl)
        for name in names:
            planted = self.p.bones[name].rotation_quaternion.copy()
            self.p.bones[name].rotation_quaternion = folded[name].slerp(planted, ease(weight))

    def tuck(self, amount=1.0, reach=0.0):
        """Fold the legs up under the body for flight; `reach` swings them forward for landing."""
        for side in ("l", "r"):
            self.p.turn(f"thigh_{side}", ACROSS, (-28.0 + 12.0 * reach) * amount - 30.0 * reach)
            self.p.turn(f"shin_{side}", ACROSS, (62.0 - 30.0 * reach) * amount)
            self.p.turn(f"tarsus_{side}", ACROSS, (105.0 - 100.0 * reach) * amount)
            self.p.turn(f"toes_{side}", ACROSS, (70.0 - 70.0 * reach) * amount)
            self.p.turn(f"hallux_{side}", ACROSS, -40.0 * amount * (1.0 - reach))


# ---------------------------------------------------------------- flap waveform


def stroke(phase, down_share=0.56):
    """Wing elevation in [-1 (bottom), 1 (top)] and the upstroke weight for one flap cycle.

    The downstroke runs from the top at phase 0 to the bottom at `down_share`.
    """
    phase %= 1.0
    if phase < down_share:
        warped = 0.5 * phase / down_share
    else:
        warped = 0.5 + 0.5 * (phase - down_share) / (1.0 - down_share)
    elevation = cos(tau * warped)
    upstroke = max(0.0, sin(tau * (warped - 0.5))) if warped > 0.5 else 0.0
    return elevation, upstroke, warped


class Library:
    """The eight bird clips for one species; times scale with body size."""

    def __init__(self, sp, rest, scale, parents, key):
        self.sp, self.rest, self.scale, self.parents, self.key = sp, rest, scale, parents, key
        self.fps = sp["fps"]
        # Larger birds move slower; capped so the longest clip (Perch) stays under the 10 s clip limit.
        self.tempo = min((sp["wingspan_m"] / 0.70) ** 0.35, 1.8)
        self.up_amp, self.down_amp = sp["flap_amplitude_deg"]
        self.flex_amount = {"confuciusornis": 0.35, "ichthyornis": 0.45, "eoenantiornis": 0.75, "argentavis": 0.22}[key]
        hip = (Vector(rest["thigh_l"][0]).z + Vector(rest["thigh_r"][0]).z) / 2.0
        self.hip = hip / scale  # reference-space hip height for lifts

    def frames(self, seconds):
        return max(2, round(seconds * self.fps))

    def clips(self):
        flap_cycles = round(self.sp["flap_hz"] * 1.0)
        hop_frames = {"confuciusornis": 24, "ichthyornis": 23, "eoenantiornis": 34, "argentavis": 30}[self.key]
        return {
            "Idle": (self.frames(4.2 * self.tempo), True, self.idle),
            "Perch": (self.frames(5.0 * self.tempo), True, self.perch),
            "LookAround": (self.frames(3.2 * self.tempo), True, self.look_around),
            "Takeoff": (self.frames(self.takeoff_seconds()), False, self.takeoff),
            "FlyFlap": (round(flap_cycles * self.fps / self.sp["flap_hz"]), True, self.fly_flap(flap_cycles)),
            "FlyGlide": (self.frames(2.4 * self.tempo), True, self.fly_glide),
            "Land": (self.frames(self.land_seconds()), False, self.land),
            "Hop": (hop_frames, True, self.hop(hop_frames)),
        }

    def bird(self, pose):
        return Bird(pose, self.sp, self.rest, self.scale, self.parents)

    # ------------------------------------------------------------ perched states

    def _folded(self, b, shuffle=0.0, droop=0.0):
        b.wings(fold=1.0 - 0.08 * shuffle, elev=-droop + 4.0 * shuffle, sweep=-3.0 * shuffle)

    def idle(self, pose, t, _frame):
        b = self.bird(pose)
        breath = sin(tau * t * 5)
        look = keys(((0.0, (0.0, 0.0, 0.0)), (0.14, (0.0, 0.0, 0.0)), (0.17, (-4.0, 26.0, 8.0)),
                     (0.36, (-4.0, 26.0, 8.0)), (0.39, (6.0, -14.0, -4.0)), (0.58, (6.0, -14.0, -4.0)),
                     (0.61, (-10.0, 4.0, 18.0)), (0.74, (-10.0, 4.0, 18.0)), (0.78, (0.0, 0.0, 0.0)),
                     (1.0, (0.0, 0.0, 0.0))), t)
        b.body(pitch=-1.0 * breath, lift=0.0015 * breath)
        b.spine(bend=0.8 * breath)
        b.neck(pitch=look[0] * 0.4, yaw=look[1] * 0.5, roll=look[2] * 0.4)
        b.head(pitch=look[0] * 0.6, yaw=look[1] * 0.5, roll=look[2] * 0.6)
        flick = pulse(t, 0.47, 0.03)
        b.tail(pitch=-4.0 + 16.0 * flick, spread=6.0 * flick)
        b.ribbons(t * 2, amplitude=2.0 + 6.0 * flick, droop=4.0)
        self._folded(b, shuffle=pulse(t, 0.86, 0.05))
        b.stand(crouch=4.0 + 1.0 * breath)

    def perch(self, pose, t, _frame):
        b = self.bird(pose)
        breath = sin(tau * t * 4)
        doze = keys(((0.0, (0.0, 0.0)), (0.30, (0.0, 0.0)), (0.40, (6.0, 10.0)), (0.62, (6.0, 10.0)),
                     (0.72, (0.0, -8.0)), (0.88, (0.0, -8.0)), (1.0, (0.0, 0.0))), t)
        b.body(pitch=-6.0 - 0.8 * breath, lift=(-0.16 * self.hip + 0.0012 * breath))
        b.spine(bend=-3.0 + 0.6 * breath)
        b.neck(pitch=-4.0 + doze[0], yaw=doze[1], tuck=0.85)
        b.head(pitch=4.0 + doze[0] * 0.5, yaw=doze[1] * 0.6)
        b.tail(pitch=-24.0 + 1.5 * breath)
        b.ribbons(t, amplitude=1.5, droop=26.0)
        self._folded(b, droop=3.0)
        b.stand(crouch=26.0, toe_curl=38.0)

    def look_around(self, pose, t, _frame):
        b = self.bird(pose)
        breath = sin(tau * t * 4)
        look = keys(((0.00, (0.0, 0.0, 0.0, 0.0)), (0.05, (0.0, 0.0, 0.0, 0.0)), (0.09, (-6.0, 62.0, 6.0, 6.0)),
                     (0.27, (-6.0, 62.0, 6.0, 6.0)), (0.30, (-14.0, 40.0, 32.0, 4.0)), (0.42, (-14.0, 40.0, 32.0, 4.0)),
                     (0.46, (4.0, -55.0, -8.0, -6.0)), (0.64, (4.0, -55.0, -8.0, -6.0)),
                     (0.67, (-20.0, -20.0, -30.0, -3.0)), (0.80, (-20.0, -20.0, -30.0, -3.0)),
                     (0.84, (0.0, 0.0, 0.0, 0.0)), (1.0, (0.0, 0.0, 0.0, 0.0))), t)
        b.body(pitch=-3.0 - 0.6 * breath, yaw=look[3], lift=0.0010 * breath + 0.05 * self.hip * 0.2)
        b.spine(twist=look[3] * 0.5)
        b.neck(pitch=look[0] * 0.4, yaw=look[1] * 0.45, roll=look[2] * 0.3, tuck=-0.25)
        b.head(pitch=look[0] * 0.6, yaw=look[1] * 0.55, roll=look[2] * 0.7)
        b.tail(pitch=-2.0, yaw=-look[3] * 0.8)
        b.ribbons(t * 2, amplitude=3.0, droop=4.0)
        self._folded(b)
        b.stand(crouch=-2.0)

    def hop(self, frames):
        speed = BIRD_HOP_MM_PER_S[self.key] / 1000.0
        distance = speed * frames / self.fps / self.scale  # reference-space hop length
        stance = 0.42

        def pose_hop(pose, t, _frame):
            b = self.bird(pose)
            if t < stance:
                s = t / stance
                foot_y = distance * stance * (s - 0.5)
                lift = 0.0
                crouch = 22.0 * sin(pi * s) ** 0.8
                air = 0.0
            else:
                s = (t - stance) / (1.0 - stance)
                foot_y = distance * stance * 0.5 - distance * stance * (3 * s * s - 2 * s * s * s)
                lift = 0.32 * self.hip * sin(pi * s)
                crouch = -6.0 * sin(pi * s)
                air = sin(pi * s)
            offset = Vector((0.0, foot_y, 0.0)) * self.scale
            b.body(pitch=-4.0 + 6.0 * air - 4.0 * (crouch / 22.0), lift=lift - 0.07 * self.hip * max(crouch, 0) / 22.0)
            b.spine(bend=2.0 * air)
            b.neck(pitch=-6.0 * air + 4.0 * (crouch / 22.0), tuck=0.1)
            b.head(pitch=-4.0 * air)
            b.tail(pitch=-6.0 + 14.0 * air)
            b.ribbons(t, amplitude=6.0, droop=6.0)
            b.wings(fold=1.0 - 0.18 * air, elev=10.0 * air, sweep=-4.0 * air)
            b.stand(crouch=max(0.0, crouch) + 4.0, offsets={"l": offset, "r": offset}, toe_curl=24.0 * air)

        return pose_hop

    # ------------------------------------------------------------ flight

    def _flight_body(self, b, t, bob=0.0):
        b.body(pitch=14.0, lift=bob)
        b.spine(bend=-2.0)
        b.neck(pitch=-10.0, tuck=-0.15)
        b.head(pitch=-6.0)
        b.tuck()

    def _flap_controls(self, phase, amplitude=1.0):
        elevation, upstroke, warped = stroke(phase)
        mid = (self.up_amp + self.down_amp) / 2.0
        half = (self.up_amp - self.down_amp) / 2.0
        elev = mid + half * elevation * amplitude
        sweep = -9.0 * sin(tau * warped) - 4.0
        pitch = -8.0 * max(0.0, sin(tau * warped)) + 22.0 * upstroke
        flex = self.flex_amount * upstroke
        fan = 6.0 * max(0.0, sin(tau * warped))
        return dict(fold=0.0, elev=elev, sweep=sweep, pitch=pitch, flex=flex, fan=fan), elevation

    def fly_flap(self, cycles):
        def pose_flap(pose, t, _frame):
            b = self.bird(pose)
            phase = t * cycles
            variation = 1.0 + 0.05 * cos(tau * t)
            controls, elevation = self._flap_controls(phase, variation)
            bob = -0.025 * self.hip * elevation
            self._flight_body(b, t, bob)
            pose.turn("pelvis", ACROSS, 1.5 * elevation)
            pose.turn("head", ACROSS, -1.5 * elevation)
            b.tail(pitch=-3.0 + 3.0 * elevation, spread=4.0)
            b.ribbons(t * max(1, cycles // 2), amplitude=7.0, droop=2.0)
            b.wings(**controls)

        return pose_flap

    def fly_glide(self, pose, t, _frame):
        """Wings held out with slow trim: every oscillation starts at zero so Land can begin on frame 0."""
        b = self.bird(pose)
        wave = sin(tau * t)
        self._flight_body(b, t, 0.004 * self.hip * wave)
        pose.turn("pelvis", FORWARD, 3.0 * wave)
        b.neck(yaw=6.0 * sin(tau * t))
        b.tail(pitch=-2.0 + 2.0 * sin(tau * 2 * t), yaw=3.0 * wave, spread=10.0)
        b.ribbons(t * 2, amplitude=5.0, droop=3.0)
        dihedral = self.sp["glide_dihedral_deg"]
        for side in ("l", "r"):
            m = mirror(side)
            b.wing(side, fold=0.0, elev=dihedral + 1.5 * sin(tau * 2 * t) + m * 1.8 * wave,
                   sweep=-2.0 + 1.5 * sin(tau * 2 * t), pitch=2.0 + 1.0 * wave, fan=4.0,
                   flex=0.04 + 0.03 * sin(tau * 2 * t))

    def takeoff_seconds(self):
        flaps = {"confuciusornis": 2, "ichthyornis": 2, "eoenantiornis": 4, "argentavis": 3}[self.key]
        return 0.16 * self.tempo + flaps / (1.12 * self.sp["flap_hz"])

    def takeoff(self, pose, t, _frame):
        """Crouch, spring and power flaps; starts on the Idle pose and ends on FlyFlap's first frame."""
        b = self.bird(pose)
        total = self.takeoff_seconds()
        crouch_end = 0.16 * self.tempo / total
        crouch = 26.0 * sin(pi * min(1.0, t / crouch_end)) ** 0.7 if t < crouch_end else 0.0
        bend = crouch / 26.0
        leap = ease((t - crouch_end * 0.7) / (crouch_end * 0.6))
        b.body(pitch=-8.0 * bend * (1 - leap) + 14.0 * leap,
               lift=0.10 * self.hip * sin(pi * leap) * (1.0 - ease((t - 0.55) / 0.45)))
        b.spine(bend=-2.0 * leap)
        b.neck(pitch=-10.0 * leap + 6.0 * bend, tuck=-0.15 * leap)
        b.head(pitch=-6.0 * leap)
        b.tail(pitch=-4.0 + 8.0 * bend + 1.0 * leap * 0.0, spread=4.0 * leap)
        b.ribbons(t, amplitude=2.0 + 5.0 * leap, droop=4.0 - 2.0 * leap)
        open_wings = ease(t / crouch_end)
        if t < crouch_end:
            b.wings(fold=1.0 - 0.75 * open_wings, elev=self.up_amp * 1.1 * open_wings, sweep=-6.0 * open_wings,
                    pitch=10.0 * open_wings, flex=0.3 * open_wings)
        else:
            flaps = (1.0 - crouch_end) * total * 1.12 * self.sp["flap_hz"]
            phase = (t - crouch_end) / (1.0 - crouch_end) * flaps
            controls, elevation = self._flap_controls(phase, 1.15 - 0.15 * ease((t - 0.7) / 0.3))
            cruise = ease((t - crouch_end) / (1.0 - crouch_end))
            pose.move("pelvis", Vector((0.0, 0.0, -0.025 * self.hip * elevation * cruise)) * self.scale)
            pose.turn("pelvis", ACROSS, 1.5 * elevation * cruise)
            pose.turn("head", ACROSS, -1.5 * elevation * cruise)
            b.tail(pitch=(1.0 + 3.0 * elevation) * cruise, spread=0.0)
            first = ease((t - crouch_end) / 0.10)
            controls["fold"] = 0.25 * (1.0 - first)
            controls["flex"] = controls["flex"] * first + 0.3 * (1.0 - first)
            b.wings(**controls)
        stand = 1.0 - ease((t - crouch_end * 0.95) / 0.30)
        b.legs(stand, crouch=4.0 + crouch, tuck=1.0)

    def land_seconds(self):
        return {"confuciusornis": 0.92, "ichthyornis": 0.86, "eoenantiornis": 0.52, "argentavis": 1.40}[self.key]

    def land(self, pose, t, _frame):
        """Flare, braking strokes, touchdown and fold; starts on FlyGlide's first frame, ends on Idle's."""
        b = self.bird(pose)
        touch = 0.62
        settle = ease((t - touch) / (1.0 - touch))
        flare = ease(t / 0.45) * (1.0 - settle)
        b.body(pitch=14.0 * (1 - ease(t / 0.4)) - 26.0 * flare,
               lift=-0.10 * self.hip * pulse(t, touch + 0.08, 0.10))
        b.spine(bend=-2.0 * (1 - settle))
        b.neck(pitch=-10.0 * (1 - settle) + 14.0 * flare, tuck=-0.15 * (1 - settle))
        b.head(pitch=-6.0 * (1 - settle) + 12.0 * flare)
        b.tail(pitch=-2.0 - 22.0 * flare - 2.0 * settle, spread=(10.0 + 20.0 * flare) * (1 - settle))
        b.ribbons(t * 2, amplitude=5.0 - 3.0 * settle + 3.0 * flare, droop=3.0 + 1.0 * settle)
        dihedral = self.sp["glide_dihedral_deg"]
        if t < touch:
            approach = ease(t / 0.25)
            brake = max(0.0, (t - 0.25) / (touch - 0.25))
            elevation = cos(tau * brake * 2.0)
            elev = dihedral + (self.up_amp * 0.6 * (0.5 + 0.5 * elevation) - 6.0) * approach
            b.wings(fold=0.0, elev=elev, sweep=-2.0 - 20.0 * approach, pitch=2.0 - 6.0 * approach + 26.0 * flare,
                    fan=4.0 + 8.0 * flare, flex=0.04 + 0.11 * approach)
        else:
            s = ease((t - touch) / (1.0 - touch) * 1.25)
            b.wings(fold=s, elev=(self.up_amp * 0.6 - 6.0 + dihedral) * (1 - s), sweep=-22.0 * (1 - s),
                    pitch=(2.0 - 6.0 + 26.0 * 0.0 + 10.0) * (1 - s), flex=0.15 * (1 - s), fan=4.0 * (1 - s))
        reach = ease((t - 0.20) / (touch - 0.20))
        planted = 1.0 - reach
        stand_offset = {side: Vector((0.0, -0.45 * self.hip, 0.35 * self.hip)) * self.scale * planted
                        for side in ("l", "r")}
        absorb = 18.0 * pulse(t, touch + 0.1, 0.12)
        b.legs(reach, crouch=4.0 + absorb, offsets=stand_offset, tuck=1.0)
