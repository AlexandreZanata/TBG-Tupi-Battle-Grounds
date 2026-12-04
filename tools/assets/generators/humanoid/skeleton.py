"""Anatomical rest skeleton of the base human and its body variations (AF06, ART-002, ART-004 `humanoid_v2`).

Authoring space is Blender's: +Z up, front toward -Y, the body's left toward
+X. Landmarks are meters for the 1.75 m reference adult in an A-pose (arms
45 degrees down), which bends cleanly both at the sides and reaching
forward. A variation warps the reference: the torso widens or narrows by
height (`hip_scale` at the pelvis, `shoulder_scale` at the chest), each limb
moves with its root joint, limbs swell or slim around their bones by
`build`, and the whole body scales to `height_m`. The canonical runtime mesh
is warped the same way through its skin weights, so every variation keeps
the family's topology and joints (ART-004-I01, ART-004-I05).
"""

from math import cos, radians, sin

from mathutils import Vector

from generators import humanoid_digits as digits

REFERENCE_HEIGHT_M = 1.75
MIDLINE = {
    "pelvis": (0.0, 0.005, 0.965),
    "lumbar": (0.0, 0.014, 1.065),
    "waist": (0.0, 0.012, 1.170),
    "chest": (0.0, 0.000, 1.300),
    "neck_base": (0.0, 0.012, 1.455),
    "skull_base": (0.0, 0.004, 1.570),
    "crown": (0.0, -0.010, 1.750),
}
_ARM_DOWN = radians(45.0)
_ARM = Vector((cos(_ARM_DOWN), 0.0, -sin(_ARM_DOWN)))
_SHOULDER = Vector((0.185, 0.015, 1.415))
_ELBOW = _SHOULDER + _ARM * 0.290 + Vector((0.0, 0.006, 0.0))
_WRIST = _ELBOW + _ARM * 0.255 + Vector((0.0, -0.010, 0.0))
_KNUCKLE = _WRIST + _ARM * 0.085
# Left side; the right side mirrors X.
ARM = {
    "sternal": (0.022, -0.030, 1.430),
    "shoulder": tuple(_SHOULDER),
    "elbow": tuple(_ELBOW),
    "wrist": tuple(_WRIST),
    "knuckle": tuple(_KNUCKLE),
    # Coarse-hand landmarks of the non-survivor sculpt (`flesh.py`); joints come from `humanoid_digits`.
    "finger_tip": tuple(_KNUCKLE + _ARM * 0.080),
    "thumb_base": tuple(_WRIST + Vector((-0.004, -0.026, -0.012))),
    "thumb_tip": tuple(_WRIST + Vector((0.020, -0.075, -0.048))),
}
LEG = {
    "hip": (0.092, 0.005, 0.925),
    "knee": (0.098, -0.012, 0.500),
    "ankle": (0.100, 0.022, 0.085),
    "ball": (0.108, -0.118, 0.026),
    "toe_tip": (0.112, -0.186, 0.020),
}
BODY_BONES = ("root", "pelvis", "spine_01", "spine_02", "spine_03", "neck", "head")
# Joints that move with the shoulder when a variation widens or narrows the chest.
ARM_PREFIXES = ("clavicle", "upperarm", "forearm", "hand") + digits.DIGITS


def _smooth(value):
    value = min(1.0, max(0.0, value))
    return value * value * (3.0 - 2.0 * value)


class Warp:
    """Map reference-space points of one joint's region to a body variation."""

    def __init__(self, anatomy):
        self.scale = anatomy["height_m"] / REFERENCE_HEIGHT_M
        self.shoulders = anatomy["shoulder_scale"]
        self.hips = anatomy["hip_scale"]
        self.build = anatomy["build"]

    def width(self, z):
        return self.hips + (self.shoulders - self.hips) * _smooth((z - 1.0) / 0.30)

    def _torso(self, point):
        return Vector((point.x * self.width(point.z), point.y, point.z))

    def _limb_shift(self, bone):
        root = Vector(ARM["shoulder"] if bone.split("_")[0] in ARM_PREFIXES else LEG["hip"])
        if bone.endswith("_r"):
            root.x = -root.x
        return self._torso(root) - root

    def shift(self, bone, point):
        """Displacement of a reference point owned by `bone`, before the overall scale."""
        point = Vector(point)
        if bone in BODY_BONES:
            return self._torso(point) - point
        return self._limb_shift(bone)

    def point(self, bone, point):
        point = Vector(point)
        return (point + self.shift(bone, point)) * self.scale


def landmarks():
    """All named reference landmarks, including mirrored limbs."""
    named = {name: Vector(value) for name, value in MIDLINE.items()}
    for sign, side in ((1, "l"), (-1, "r")):
        for table in (ARM, LEG):
            for name, (x, y, z) in table.items():
                named[f"{name}_{side}"] = Vector((sign * x, y, z))
    return named


def bones():
    """Head and tail of every `humanoid_v2` joint at the reference rest pose."""
    p = landmarks()
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["pelvis"], p["lumbar"]),
        "spine_01": (p["lumbar"], p["waist"]),
        "spine_02": (p["waist"], p["chest"]),
        "spine_03": (p["chest"], p["neck_base"]),
        "neck": (p["neck_base"], p["skull_base"]),
        "head": (p["skull_base"], p["crown"]),
    }
    for side in ("l", "r"):
        result[f"clavicle_{side}"] = (p[f"sternal_{side}"], p[f"shoulder_{side}"])
        result[f"upperarm_{side}"] = (p[f"shoulder_{side}"], p[f"elbow_{side}"])
        result[f"forearm_{side}"] = (p[f"elbow_{side}"], p[f"wrist_{side}"])
        result[f"hand_{side}"] = (p[f"wrist_{side}"], p[f"knuckle_{side}"])
        s = 1.0 if side == "l" else -1.0
        wrist = tuple(p[f"wrist_{side}"])
        for name, (head, tail) in digits.local_bones().items():
            result[f"{name}_{side}"] = (Vector(digits.to_world(head, s, wrist)), Vector(digits.to_world(tail, s, wrist)))
        result[f"thigh_{side}"] = (p[f"hip_{side}"], p[f"knee_{side}"])
        result[f"shin_{side}"] = (p[f"knee_{side}"], p[f"ankle_{side}"])
        result[f"foot_{side}"] = (p[f"ankle_{side}"], p[f"ball_{side}"])
        result[f"toe_{side}"] = (p[f"ball_{side}"], p[f"toe_tip_{side}"])
    return result


def warped_bones(warp):
    return {name: (warp.point(name, head), warp.point(name, tail)) for name, (head, tail) in bones().items()}
