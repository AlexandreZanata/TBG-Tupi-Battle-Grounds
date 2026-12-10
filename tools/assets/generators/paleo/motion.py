"""Parametric 30 Hz clips for the Prehistoric Wildlife rigs (ADR-0042).

One clip library serves every species: locomotion from the shared planted-foot
solver (`generators.quadruped.motion`) and gait tracks (`generators.gait`), so
stance feet never slide at the registry speeds; living-world gestures
(LookAround, Alert, Feed) that start and end at rest; reactions; and the
offensive clips each species' authority actions need. Amplitudes scale with
the built hip height, so one library fits a 0.5 m ornithopod and a 2 m
abelisaurid.
"""

from math import cos, radians, sin, tau

import bpy
from mathutils import Quaternion, Vector

from generators import gait
from generators.quadruped import motion as shared
from generators.quadruped.motion import ACROSS, FORWARD, FPS, UP, ease, sample

HIND = ("thigh", "shin", "foot", "toe")
FORE = ("upperarm", "forearm", "hand", "finger")
GESTURE_SECONDS = {"Idle": 3.2, "LookAround": 3.4, "Alert": 2.6, "Feed": 3.8, "Hit": 0.4, "Death": 1.7,
                   "Windup": 0.8, "Rest": 4.0}
DEATH_SETTLED = 40


def segments(plan):
    return {"hind": HIND} if plan == "biped" else {"hind": HIND, "fore": FORE}


class Library:
    """The clip set of one species; `frames` and `pose` plug into `shared.bake`."""

    def __init__(self, key, spec, family_spec, clip_names, tail_count):
        self.key = key
        self.spec = spec
        self.plan = spec["plan"]
        self.speeds = family_spec["speeds"]
        self.contact = family_spec.get("contact", {})
        self.clips = list(clip_names)
        self.tails = [f"tail_{index:02d}" for index in range(1, tail_count + 1)]
        self.limbs = [("hind", "l"), ("hind", "r")]
        if self.plan != "biped":
            self.limbs += [("fore", "l"), ("fore", "r")]
        self.herbivore = spec["pupil"] == "round"

    # -- timing -------------------------------------------------------------------
    def frames(self, hip_height):
        frames = {}
        for clip in self.clips:
            if clip in ("Walk", "Run", "Charge"):
                speed = self.speeds[{"Walk": "walk", "Run": "run", "Charge": "charge"}[clip]] / 1000
                frames[clip] = gait.cycle_frames(speed, hip_height, FPS)
            elif clip in GESTURE_SECONDS:
                frames[clip] = round(GESTURE_SECONDS[clip] * FPS)
            else:
                contact = self.contact.get(clip, 9)
                frames[clip] = contact + max(12, round(contact * 1.1))
        return frames

    # -- shared posing helpers ------------------------------------------------------
    @staticmethod
    def move(pose, vector):
        pose.move("pelvis", vector)

    def tail(self, pose, yaw, lift=0.0, wave=0.0, phase=0.0):
        """Spread a yaw and lift along the tail; `wave` delays the tip for a whip."""
        count = len(self.tails)
        for index, bone in enumerate(self.tails):
            share = (index + 1) / count
            lag = sin(phase - wave * share) if wave else 1.0
            pose.turn(bone, UP, yaw * (0.55 + 0.6 * share) / count * 2.0 * lag)
            pose.turn(bone, ACROSS, -lift * (1.2 - share) / count * 2.0)

    @staticmethod
    def neck(pose, pitch, yaw=0.0, head_pitch=None, roll=0.0):
        """Positive pitch lowers the head; yaw turns it to the animal's left."""
        pose.turn("neck_01", ACROSS, pitch * 0.55)
        pose.turn("neck_02", ACROSS, pitch * 0.35)
        pose.turn("head", ACROSS, pitch * 0.10 if head_pitch is None else head_pitch)
        pose.turn("neck_01", UP, yaw * 0.40)
        pose.turn("neck_02", UP, yaw * 0.35)
        pose.turn("head", UP, yaw * 0.25)
        if roll:
            pose.turn("head", FORWARD, roll)

    def arms(self, pose, swing=0.0, tuck=0.0):
        if self.plan != "biped":
            return
        for side, sign in (("l", 1.0), ("r", -1.0)):
            pose.turn(f"arm_{side}", ACROSS, -swing * sign - tuck)
            pose.turn(f"forearm_{side}", ACROSS, tuck * 0.6)

    def planted(self):
        return {limb: (Vector(), 0.0, 0.0) for limb in self.limbs}

    def gait_feet(self, phase, frames, speed_mm, duty, offsets, clearance, push):
        travel = gait.stance_travel(speed_mm / 1000, frames, FPS, duty)
        feet = {}
        for limb, side in self.limbs:
            at = (phase - offsets[f"{limb}_{side}"]) % 1.0
            feet[(limb, side)] = shared.foot(at, travel, duty, clearance, push, fold=10.0, lift_toes=22.0)
        return feet

    # -- loops -----------------------------------------------------------------------
    def idle(self, pose, phase):
        breath = sin(tau * phase * 2)
        look = sin(tau * phase + 0.7)
        self.move(pose, UP * (0.004 * breath * pose.size))
        pose.turn("spine_01", ACROSS, -0.6 * breath)
        pose.turn("spine_02", ACROSS, 0.6 * breath)
        self.neck(pose, 1.5 * sin(tau * phase), yaw=4.0 * look)
        pose.turn("jaw", ACROSS, 0.8 + 0.8 * max(0.0, breath))
        self.tail(pose, 5.0 * sin(tau * phase + 0.4), lift=2.0 * breath)
        self.arms(pose, tuck=2.0 * breath)
        return self.planted()

    def locomotion(self, pose, phase, frames, clip):
        speed = self.speeds[{"Walk": "walk", "Run": "run", "Charge": "charge"}[clip]]
        running = clip != "Walk"
        beat = tau * phase
        size = pose.size
        biped = self.plan == "biped"
        if biped:
            offsets = {"hind_l": 0.0, "hind_r": 0.5}
            duty = 0.36 if running else 0.62
        elif self.plan == "chelonian":
            offsets = {"hind_l": 0.0, "fore_r": 0.05, "hind_r": 0.5, "fore_l": 0.55}
            duty = 0.72 if running else 0.80
        else:
            offsets = ({"hind_l": 0.0, "fore_r": 0.06, "hind_r": 0.5, "fore_l": 0.56} if running
                       else {"hind_l": 0.0, "fore_l": 0.25, "hind_r": 0.5, "fore_r": 0.75})
            duty = 0.50 if running else 0.70
        bob = (0.030 if running else 0.012) * size
        sway = (0.010 if running else 0.014) * size
        twice = beat * 2 if biped else beat * 2
        self.move(pose, UP * (bob * cos(twice) - bob) + Vector((sway * sin(beat), 0.0, 0.0)))
        lean = (8.0 if clip == "Charge" else 5.0) if running and biped else 0.0
        pose.turn("pelvis", ACROSS, lean)
        pose.turn("pelvis", UP, (3.0 if biped else 2.0) * sin(beat))
        pose.turn("pelvis", FORWARD, 2.0 * sin(beat))
        pose.turn("spine_01", UP, -1.5 * sin(beat + 0.4))
        pose.turn("spine_02", UP, -1.5 * sin(beat + 0.6))
        head_low = 12.0 if clip == "Charge" else 0.0
        self.neck(pose, -lean + head_low + (3.0 if running else 2.0) * cos(twice - 1.2), yaw=-2.5 * sin(beat + 1.0),
                  head_pitch=-lean * 0.4 + head_low * 0.3)
        pose.turn("jaw", ACROSS, 6.0 if clip == "Charge" else 1.0)
        self.tail(pose, -(6.0 if running else 8.0) * sin(beat + 0.8), lift=lean * 0.8 + 3.0, wave=1.2, phase=beat)
        self.arms(pose, swing=(5.0 if running else 3.0) * sin(beat), tuck=8.0 if running else 2.0)
        clearance = (0.10 if running else 0.06) * size
        if self.plan == "chelonian":
            clearance = 0.12 * size
        return self.gait_feet(phase, frames, speed, duty, offsets, clearance, push=12.0 if running else 8.0)

    def windup(self, pose, phase):
        shiver = sin(tau * phase * 2)
        self.move(pose, (UP * -0.05 + Vector((0.0, 0.03, 0.0))) * pose.size)
        pose.turn("pelvis", ACROSS, 4.0)
        self.neck(pose, 10.0 + 1.5 * shiver, head_pitch=-6.0)
        pose.turn("jaw", ACROSS, 16.0 + 3.0 * shiver)
        self.tail(pose, 3.0 * shiver, lift=10.0)
        self.arms(pose, tuck=10.0)
        return self.planted()

    # -- gestures (start and end at rest) ----------------------------------------------
    def look_around(self, pose, index, frames):
        t = index / frames
        first = ease(t / 0.22) * (1.0 - ease((t - 0.36) / 0.16))
        second = ease((t - 0.48) / 0.18) * (1.0 - ease((t - 0.80) / 0.18))
        yaw = 38.0 * first - 38.0 * second
        rise = ease(t / 0.15) * (1.0 - ease((t - 0.85) / 0.15))
        self.neck(pose, -6.0 * rise, yaw=yaw, head_pitch=-3.0 * rise)
        pose.turn("spine_02", UP, yaw * 0.10)
        self.tail(pose, -yaw * 0.15)
        return self.planted()

    def alert(self, pose, index, frames):
        t = index / frames
        rise = ease(t / 0.18) * (1.0 - ease((t - 0.78) / 0.22))
        twitch = sin(tau * t * 3) * rise
        self.move(pose, UP * (0.02 * pose.size * rise))
        pose.turn("pelvis", ACROSS, -4.0 * rise)
        self.neck(pose, -16.0 * rise, yaw=6.0 * twitch, head_pitch=6.0 * rise)
        pose.turn("jaw", ACROSS, 2.0 * rise)
        self.tail(pose, 2.0 * twitch, lift=8.0 * rise)
        self.arms(pose, tuck=6.0 * rise)
        return self.planted()

    def feed(self, pose, index, frames):
        t = index / frames
        down = ease(t / 0.22) * (1.0 - ease((t - 0.80) / 0.20))
        chew = max(0.0, sin(tau * t * 5.0)) * ease((t - 0.25) / 0.1) * (1.0 - ease((t - 0.72) / 0.08))
        if self.plan == "biped":
            pose.turn("pelvis", ACROSS, 24.0 * down)
            self.move(pose, UP * (-0.04 * pose.size * down))
            self.neck(pose, 34.0 * down + 3.0 * chew, head_pitch=16.0 * down)
            self.tail(pose, 3.0 * sin(tau * t * 2), lift=4.0 * down)
        elif self.plan == "chelonian":
            self.neck(pose, 18.0 * down + 2.0 * chew, head_pitch=10.0 * down)
        else:
            pose.turn("spine_02", ACROSS, 6.0 * down)
            self.neck(pose, 46.0 * down + 3.0 * chew, head_pitch=14.0 * down)
            self.tail(pose, 4.0 * sin(tau * t * 2), lift=2.0 * down)
        pose.turn("jaw", ACROSS, 2.0 + 10.0 * chew)
        return self.planted()

    def rest(self, pose, index, frames):
        """Settle down and hold (Creature Lab): ease in, breathe slowly, ease back to rest pose."""
        t = index / frames
        down = ease(t / 0.25) * (1.0 - ease((t - 0.82) / 0.18))
        breath = sin(tau * t * 1.5)
        depth = (0.10 if self.plan == "biped" else 0.045) * pose.size
        self.move(pose, UP * (-depth * down + 0.003 * breath * pose.size * down))
        pose.turn("pelvis", ACROSS, (-1.4 if self.plan == "chelonian" else -3.0) * down)
        self.neck(pose, 12.0 * down + 1.5 * breath * down, yaw=2.0 * sin(tau * t) * down,
                  head_pitch=8.0 * down)
        pose.turn("jaw", ACROSS, 3.0 * down + 1.0 * max(0.0, breath) * down)
        self.tail(pose, 6.0 * sin(tau * t + 0.3) * down, lift=-5.0 * down + 1.5 * breath * down)
        self.arms(pose, tuck=4.0 * down)
        return self.planted()

    def hit(self, pose, index, frames):
        jolt = ease(index / 2.0) * (1.0 - ease((index - 2.0) / max(frames - 2.0, 1.0)))
        self.move(pose, (Vector((0.0, 0.04, 0.0)) - UP * 0.02) * (jolt * pose.size))
        pose.turn("pelvis", FORWARD, 4.0 * jolt)
        self.neck(pose, -8.0 * jolt, yaw=10.0 * jolt)
        pose.turn("jaw", ACROSS, 12.0 * jolt)
        self.tail(pose, 10.0 * jolt, lift=6.0 * jolt)
        self.arms(pose, tuck=12.0 * jolt)
        return self.planted()

    def death(self, pose, index):
        frame = min(index, DEATH_SETTLED)
        buckle = ease(frame / 14.0)
        roll = ease((frame - 10.0) / (DEATH_SETTLED - 10.0))
        slump = ease((frame - 18.0) / (DEATH_SETTLED - 18.0))
        width = self.spec["girth"]["belly"][0]
        drop = pose.size - width * 1.05 if self.plan == "biped" else pose.size * 0.55
        self.move(pose, UP * -(drop * (0.55 * buckle + 0.45 * roll)) + Vector((-width * 0.6 * roll, 0.0, 0.0)))
        pose.turn("pelvis", FORWARD, 72.0 * roll)
        self.neck(pose, 18.0 * buckle - 30.0 * slump, yaw=-14.0 * slump, head_pitch=-12.0 * slump)
        pose.turn("jaw", ACROSS, 4.0 + 10.0 * buckle)
        self.tail(pose, -14.0 * slump, lift=-10.0 * buckle)
        self.arms(pose, tuck=-20.0 * slump)
        return roll

    def death_feet(self, pose, roll):
        turn = Quaternion(FORWARD, radians(72.0))
        feet = {}
        for limb, side in self.limbs:
            reach = Vector((0.0, -0.10, -0.55)) * pose.size
            resting = pose.hip(limb, side) + turn @ reach - pose.ball_rest(limb, side)
            resting.z = (0.10 if side == "r" else 0.24) * pose.size - pose.ball_rest(limb, side).z
            feet[(limb, side)] = (Vector().lerp(resting, roll), 18.0 * roll, 10.0 * roll)
        return feet

    # -- offense -------------------------------------------------------------------------
    def bite(self, pose, index, clip):
        """Snap: open on the windup, close at the contact frame, recover."""
        contact = self.contact.get(clip, 8)
        low = clip == "AttackLow"
        keys = (
            (0, (0.0, 0.0, 0.0, 0.0)),
            (max(1, contact - 5), (-0.04, -8.0, 26.0, 6.0)),
            (contact, (0.10, 14.0 + (16.0 if low else 0.0), 2.0, -4.0)),
            (contact + 5, (0.06, 8.0 + (10.0 if low else 0.0), 4.0, -2.0)),
            (contact + max(12, round(contact * 1.1)), (0.0, 0.0, 0.0, 0.0)),
        )
        drive, neck, jaw, lean = sample(keys, index)
        self.move(pose, Vector((0.0, -drive * pose.size, 0.0)))
        pose.turn("pelvis", ACROSS, lean + (6.0 if low else 0.0) * (drive > 0.05))
        self.neck(pose, neck, head_pitch=neck * 0.2)
        pose.turn("jaw", ACROSS, jaw)
        self.tail(pose, 0.0, lift=-lean * 2.0)
        self.arms(pose, tuck=-lean * 2.0)
        return self.planted()

    def heavy_bite(self, pose, index):
        """Planted bite: rear back during the authority windup, lunge to close at contact."""
        contact = self.contact["HeavyBite"]
        keys = (
            (0, (0.0, 0.0, 0.0, 0.0)),
            (contact - 6, (-0.06, -16.0, 30.0, -6.0)),
            (contact, (0.12, 16.0, 2.0, 6.0)),
            (contact + 6, (0.08, 10.0, 6.0, 3.0)),
            (contact + max(12, round(contact * 1.1)), (0.0, 0.0, 0.0, 0.0)),
        )
        drive, neck, jaw, lean = sample(keys, index)
        self.move(pose, Vector((0.0, -drive * pose.size, 0.0)))
        pose.turn("pelvis", ACROSS, lean)
        self.neck(pose, neck, head_pitch=neck * 0.25)
        pose.turn("jaw", ACROSS, jaw if self.plan == "biped" else jaw * 0.4)
        self.tail(pose, 0.0, lift=-lean * 1.6)
        return self.planted()

    def tail_sweep(self, pose, index):
        """Rear sweep: coil the tail to one side through the windup, whip across at contact."""
        contact = self.contact["TailSweep"]
        keys = (
            (0, (0.0, 0.0, 0.0)),
            (max(2, contact - 6), (-14.0, -40.0, 8.0)),
            (contact, (16.0, 46.0, 4.0)),
            (contact + 5, (18.0, 50.0, 2.0)),
            (contact + max(12, round(contact * 1.1)), (0.0, 0.0, 0.0)),
        )
        pelvis_yaw, tail_yaw, lift = sample(keys, index)
        pose.turn("pelvis", UP, pelvis_yaw)
        pose.turn("spine_01", UP, -pelvis_yaw * 0.4)
        pose.turn("spine_02", UP, -pelvis_yaw * 0.3)
        self.neck(pose, 4.0, yaw=-pelvis_yaw * 0.5)
        self.tail(pose, tail_yaw, lift=lift)
        return self.planted()

    def rear_strike(self, pose, index, clip):
        """Mussaurus thumb-claw swipe and Secernosaurus forelimb stomp: rear, then strike down at contact."""
        contact = self.contact.get(clip, 11)
        keys = (
            (0, (0.0, 0.0)),
            (contact - 5, (1.0, 0.0)),
            (contact, (0.15, 1.0)),
            (contact + 6, (0.05, 0.4)),
            (contact + max(12, round(contact * 1.1)), (0.0, 0.0)),
        )
        rear, strike = sample(keys, index)
        feet = self.planted()
        if self.plan == "biped":
            pose.turn("pelvis", ACROSS, -12.0 * rear)
            self.neck(pose, 8.0 * rear - 6.0 * strike, head_pitch=6.0 * rear)
            for side, sign in (("l", 1.0), ("r", -1.0)):
                pose.turn(f"arm_{side}", ACROSS, -50.0 * rear + 40.0 * strike)
                pose.turn(f"arm_{side}", UP, 10.0 * sign * rear)
                pose.turn(f"forearm_{side}", ACROSS, -30.0 * rear + 20.0 * strike)
            self.tail(pose, 0.0, lift=-10.0 * rear)
            return feet
        pose.turn("pelvis", ACROSS, -9.0 * rear)
        self.neck(pose, -10.0 * rear + 8.0 * strike, head_pitch=4.0 * rear)
        lift = Vector((0.0, -0.05 * rear, 0.22 * rear)) * pose.size
        for side in ("l", "r"):
            feet[("fore", side)] = (lift, -20.0 * rear, 10.0 * rear)
        self.tail(pose, 0.0, lift=-8.0 * rear)
        return feet

    def max_lateral_deg(self, limb):
        """Anatomical lateral bend-plane bound per body plan; None preserves sprawled reptiles."""
        if self.plan == "chelonian":
            return None
        if self.plan == "biped":
            return 2.5
        if limb == "fore" and self.spec.get("fore", {}).get("abduct"):
            return 14.0
        return 4.0 if limb == "hind" else 5.0

    # -- dispatch ---------------------------------------------------------------------------
    def pose(self, pose, clip, index, frames):
        for bone in pose.bones:
            bone.rotation_quaternion = Quaternion()
            bone.location = Vector()
        count = frames[clip]
        phase = index % count / count
        roll = None
        if clip == "Idle":
            feet = self.idle(pose, phase)
        elif clip in ("Walk", "Run", "Charge"):
            feet = self.locomotion(pose, phase, count, clip)
        elif clip == "Windup":
            feet = self.windup(pose, phase)
        elif clip == "LookAround":
            feet = self.look_around(pose, index, count)
        elif clip == "Alert":
            feet = self.alert(pose, index, count)
        elif clip == "Feed":
            feet = self.feed(pose, index, count)
        elif clip == "Rest":
            feet = self.rest(pose, index, count)
        elif clip == "Hit":
            feet = self.hit(pose, index, count)
        elif clip == "HeavyBite":
            feet = self.heavy_bite(pose, index)
        elif clip == "TailSweep":
            feet = self.tail_sweep(pose, index)
        elif clip == "Attack" and self.key in ("mussaurus", "secernosaurus"):
            feet = self.rear_strike(pose, index, clip)
        elif clip in ("Attack", "AttackLow"):
            feet = self.bite(pose, index, clip)
        else:
            roll = self.death(pose, index)
            feet = None
        bpy.context.view_layer.update()
        if feet is None:
            feet = self.death_feet(pose, roll)
        for limb, side in self.limbs:
            offset, sole, toes = feet[(limb, side)]
            pose.leg(limb, side, offset, sole, toes, max_lateral_deg=self.max_lateral_deg(limb))


def bake(armature, rest, library):
    """Bake every clip of `library` at 30 Hz into its own action and NLA strip."""
    rest = {name: (tuple(head), tuple(tail)) for name, (head, tail) in rest.items()}
    shared.bake(armature, rest, 1.0, library.frames, library.pose, 1.0, segments(library.plan))
