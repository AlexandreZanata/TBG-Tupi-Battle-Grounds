"""Parametric rest skeletons for the Prehistoric Wildlife species (ADR-0042).

Authoring space is the factory standard: +Z up, -Y forward (snout), +X the
animal's left, meters at final size, ground at Z = 0. A species spec
(`species.py`) gives segment lengths and angles; this module turns them into
joint landmarks and Game Rig bones. The flesh (`flesh.py`) is built on the
same landmarks, so the skin and the rig always agree.
"""

import numpy as np

FORWARD = np.array((0.0, -1.0, 0.0))
UP = np.array((0.0, 0.0, 1.0))


def _limb(start, segments, abduct=()):
    """Joints down a limb. Each segment is (length, pitch): pitch 0 points straight
    down, positive swings the distal end forward (-Y). `abduct` (degrees per
    segment) swings it outward (+X) for sprawling limbs."""
    points = [np.asarray(start, float)]
    for index, (length, pitch) in enumerate(segments):
        angle = np.radians(pitch)
        out = np.radians(abduct[index]) if index < len(abduct) else 0.0
        step = np.array((np.sin(out), -np.sin(angle) * np.cos(out), -np.cos(angle) * np.cos(out)))
        points.append(points[-1] + length * step)
    return points


def _curve(start, segments):
    """Joints along the midline. Each segment is (length, elevation): elevation 0
    points forward, positive up. A negative length walks backward (the tail)."""
    points = [np.asarray(start, float)]
    for length, elevation in segments:
        angle = np.radians(elevation)
        direction = np.array((0.0, -np.cos(angle), np.sin(angle)))
        points.append(points[-1] + length * direction)
    return points


def _leg_drop(limb):
    """Height of the limb's first joint above the ground when its ball rests at `ball_z`."""
    joints = _limb((0.0, 0.0, 0.0), limb["segments"], limb.get("abduct", ()))
    return limb["ball_z"] - joints[-1][2]


def _place_limb(limb, top, sign):
    joints = _limb((0.0, top[1], top[2]), limb["segments"], limb.get("abduct", ()))
    joints = [np.array((sign * (limb["x"] + limb.get("splay", 0.0) * index + j[0]), j[1], j[2]))
              for index, j in enumerate(joints)]
    ball = joints[-1]
    tip = ball + np.array((sign * limb.get("toe_splay", 0.0), -limb["toe"], limb["toe_z"] - ball[2]))
    return joints + [tip]


class Skeleton:
    """Joint landmarks and Game Rig bones for one species spec."""

    def __init__(self, spec):
        self.spec = spec
        self.plan = spec["plan"]
        hind = spec["hind"]
        self.hip_height = _leg_drop(hind)
        fore = spec.get("fore")
        trunk = spec["trunk"]
        hip_joint = np.array((0.0, 0.0, self.hip_height))
        # The vertebral column runs above the hip and shoulder joints.
        self.hip = hip_joint + UP * trunk["hip_dorsal"]
        if self.plan == "biped":
            shoulder_z = self.hip[2] + trunk["rise"]
        else:
            shoulder_z = _leg_drop(fore) + trunk["shoulder_dorsal"]
        self.shoulder = np.array((0.0, -trunk["length"], shoulder_z))
        self.legs = {side: _place_limb(hind, hip_joint, sign) for side, sign in (("l", 1.0), ("r", -1.0))}
        if self.plan == "biped":
            glenoid = self.shoulder + np.array((0.0, trunk.get("glenoid_back", 0.0), -fore["drop"]))
            self.arms = {side: self._arm(fore, glenoid, sign) for side, sign in (("l", 1.0), ("r", -1.0))}
        else:
            glenoid = np.array((0.0, self.shoulder[1] + trunk.get("glenoid_back", 0.0), _leg_drop(fore)))
            self.arms = {side: _place_limb(fore, glenoid, sign) for side, sign in (("l", 1.0), ("r", -1.0))}
        self.neck = _curve(self.shoulder, spec["neck"])
        head = spec["head"]
        self.skull_base = self.neck[-1]
        self.snout = _curve(self.skull_base, [(head["length"], head["pitch"])])[-1]
        along = (self.snout - self.skull_base) / head["length"]
        below = np.cross(along, np.array((1.0, 0.0, 0.0)))  # points down and back from the skull axis
        below = -below if below[2] > 0 else below
        self.jaw_hinge = self.skull_base + along * head["length"] * head["hinge_forward"] + below * head["depth"] * 0.48
        self.jaw_tip = self.snout + along * -head["length"] * head["jaw_short"] + below * head["depth"] * head["chin"]
        self.eye = (self.skull_base + along * head["length"] * head["eye_forward"]
                    + UP * head["depth"] * head["eye_up"])
        self.tail = _curve(self.hip, [(-length, elevation) for length, elevation in spec["tail"]])

    @staticmethod
    def _arm(fore, glenoid, sign):
        joints = _limb(glenoid, fore["segments"])
        return [np.array((sign * (fore["x"] + fore.get("splay", 0.0) * index), j[1], j[2]))
                for index, j in enumerate(joints)]

    def bones(self):
        """Game Rig rest bones (head, tail) in meters."""
        spine_mid = self.hip + (self.shoulder - self.hip) * 0.55
        pelvis_tip = self.hip + (self.shoulder - self.hip) * 0.18
        bones = {
            "root": (np.zeros(3), np.array((0.0, -0.1, 0.0))),
            "pelvis": (self.hip.copy(), pelvis_tip),
            "spine_01": (pelvis_tip, spine_mid),
            "spine_02": (spine_mid, self.shoulder.copy()),
            "neck_01": (self.neck[0], self.neck[1]),
            "neck_02": (self.neck[1], self.neck[2]),
            "head": (self.skull_base.copy(), self.snout.copy()),
            "jaw": (self.jaw_hinge, self.jaw_tip),
        }
        for index in range(len(self.tail) - 1):
            bones[f"tail_{index + 1:02d}"] = (self.tail[index], self.tail[index + 1])
        hind_names = ("thigh", "shin", "foot", "toe")
        fore_names = ("arm", "forearm", "hand") if self.plan == "biped" else ("upperarm", "forearm", "hand", "finger")
        for side in ("l", "r"):
            leg, arm = self.legs[side], self.arms[side]
            for index, name in enumerate(hind_names):
                bones[f"{name}_{side}"] = (leg[index], leg[index + 1])
            for index, name in enumerate(fore_names):
                bones[f"{name}_{side}"] = (arm[index], arm[index + 1])
        return bones
