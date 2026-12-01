"""Anatomical rest skeleton for the Stylized Realism Carnotaurus sastrei mount.

Authoring space matches the factory standard: +Z up, -Y forward (snout), +X is
the animal's left. Landmarks are in meters for the 2.25 m reference animal
(ground to brow horn tips); the generator scales the built body and rig
together to the recipe `height_m`.

Proportions follow Carnotaurus sastrei: deep boxy bulldog skull with twin
supraorbital bull horns, thick muscular bull neck, laterally compressed deep
chest (giving the human rider a natural straddle at `spine_01`), tiny vestigial
forelimbs tucked against the sternum, massive cursorial thighs, and a heavy
counterbalancing tail.
"""

from mathutils import Vector

MIDLINE = {
    "hip": (0.0, 0.36, 1.32),
    "pelvis_tip": (0.0, 0.12, 1.34),
    "chest": (0.0, -0.14, 1.37),
    "shoulder": (0.0, -0.52, 1.40),
    "neck_mid": (0.0, -0.72, 1.66),
    "skull_base": (0.0, -0.88, 1.90),
    "snout": (0.0, -1.32, 1.85),
    "jaw_hinge": (0.0, -0.94, 1.77),
    "jaw_tip": (0.0, -1.30, 1.72),
}
REGION_OF = {
    "neck_mid": "neck",
    "skull_base": "neck",
    "snout": "head",
    "jaw_hinge": "head",
    "jaw_tip": "head",
}
TAIL = (
    (0.0, 0.36, 1.32),
    (0.0, 0.78, 1.34),
    (0.0, 1.20, 1.31),
    (0.0, 1.63, 1.26),
    (0.0, 2.06, 1.20),
    (0.0, 2.48, 1.14),
    (0.0, 2.88, 1.09),
)
# Left side; the right side mirrors X.
LEG = {
    "hip_joint": (0.162, 0.36, 1.24),
    "knee": (0.205, 0.06, 0.79),
    "ankle": (0.190, 0.50, 0.30),
    "ball": (0.184, 0.36, 0.056),
    "toe_tip": (0.190, 0.11, 0.032),
}
# Authentic vestigial Carnotaurus arms: short, stubby, angled backward against the deep chest.
ARM = {
    "glenoid": (0.165, -0.51, 1.18),
    "elbow": (0.198, -0.43, 1.07),
    "wrist": (0.194, -0.48, 1.01),
    "hand_tip": (0.184, -0.50, 0.96),
}

# Heroic elevated-camera stylization: slightly bolder head & horn presence.
HEAD_STYLE = 1.06


class Warp:
    """Map reference-space points of one body region to the recipe proportions."""

    def __init__(self, anatomy):
        self.width = anatomy["body_width_scale"]
        self.legs = anatomy["leg_length_scale"]
        self.neck = anatomy["neck_length_scale"]
        self.head = anatomy["head_scale"] * HEAD_STYLE
        self.tail = anatomy["tail_length_scale"]
        self.lift = 1.12 * (self.legs - 1.0)
        self.shoulder = self._body(Vector(MIDLINE["shoulder"]))
        old_base = self._body(Vector(MIDLINE["skull_base"]))
        self.skull_base = self.shoulder + (old_base - self.shoulder) * self.neck
        self.head_shift = self.skull_base - old_base
        self.hip = self._body(Vector(MIDLINE["hip"]))

    def _body(self, point):
        return Vector((point.x * self.width, point.y, point.z + self.lift))

    def point(self, value, region):
        point = Vector(value)
        if region == "leg":
            z = point.z + self.lift * max(0.0, point.z - 0.055) / 1.185
            return Vector((point.x * self.width, point.y, z))
        point = self._body(point)
        if region == "neck":
            return self.shoulder + (point - self.shoulder) * self.neck
        if region == "head":
            return self.skull_base + (point + self.head_shift - self.skull_base) * self.head
        if region == "tail":
            return Vector((point.x, self.hip.y + (point.y - self.hip.y) * self.tail, point.z))
        return point

    def radius(self, value, region):
        return value * self.head if region == "head" else value


def landmarks(anatomy):
    """All named landmarks, including mirrored limbs and the tail chain."""
    warp = Warp(anatomy)
    named = {name: warp.point(value, REGION_OF.get(name, "body")) for name, value in MIDLINE.items()}
    for index, value in enumerate(TAIL):
        named[f"tail_{index}"] = warp.point(value, "tail")
    for sign, side in ((1, "l"), (-1, "r")):
        for name, (x, y, z) in LEG.items():
            named[f"{name}_{side}"] = warp.point((sign * x, y, z), "leg")
        for name, (x, y, z) in ARM.items():
            named[f"{name}_{side}"] = warp.point((sign * x, y, z), "body")
    return named


def bones(anatomy):
    """Head and tail of every `carnotaurus_heavy_v1` joint, in authoring space."""
    p = landmarks(anatomy)
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["pelvis_tip"]),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck_01": (p["shoulder"], p["neck_mid"]),
        "neck_02": (p["neck_mid"], p["skull_base"]),
        "head": (p["skull_base"], p["snout"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
    }
    for index in range(1, 7):
        result[f"tail_{index:02}"] = (p[f"tail_{index - 1}"], p[f"tail_{index}"])
    for side in ("l", "r"):
        result[f"thigh_{side}"] = (p[f"hip_joint_{side}"], p[f"knee_{side}"])
        result[f"shin_{side}"] = (p[f"knee_{side}"], p[f"ankle_{side}"])
        result[f"foot_{side}"] = (p[f"ankle_{side}"], p[f"ball_{side}"])
        result[f"toe_{side}"] = (p[f"ball_{side}"], p[f"toe_tip_{side}"])
        result[f"arm_{side}"] = (p[f"glenoid_{side}"], p[f"elbow_{side}"])
        result[f"forearm_{side}"] = (p[f"elbow_{side}"], p[f"wrist_{side}"])
        result[f"hand_{side}"] = (p[f"wrist_{side}"], p[f"hand_tip_{side}"])
    return result
