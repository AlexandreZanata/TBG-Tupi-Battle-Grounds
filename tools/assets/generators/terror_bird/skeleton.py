"""Anatomical rest skeleton for Phorusrhacos / Kelenken (South American Terror Bird).

Authoring space: +Z up, -Y forward (hooked beak tip), +X animal's left.
Landmarks are in meters for the 2.00 m reference bird; the builder scales the
completed mesh and rig cleanly to the recipe `height_m`.

Proportions emphasize the unmistakable terror bird silhouette:
- Tall upright S-curved neck carrying a massive, deep hooked raptor skull
- Compact oval feathered body with short flared vestigial wings and broad tail fan
- Long slender cursorial running legs with three forward taloned toes
"""

from mathutils import Vector

MIDLINE = {
    "hip": (0.0, 0.16, 1.12),
    "pelvis_tip": (0.0, -0.02, 1.14),
    "chest": (0.0, -0.18, 1.18),
    "shoulder": (0.0, -0.38, 1.24),
    "neck_mid": (0.0, -0.44, 1.54),
    "skull_base": (0.0, -0.48, 1.80),
    "beak_tip": (0.0, -0.98, 1.76),
    "jaw_hinge": (0.0, -0.55, 1.72),
    "jaw_tip": (0.0, -0.90, 1.69),
}
REGION_OF = {
    "neck_mid": "neck",
    "skull_base": "neck",
    "beak_tip": "head",
    "jaw_hinge": "head",
    "jaw_tip": "head",
}
# Short feathered avian tail fan (3 bones — NOT a long lizard tail!)
TAIL = (
    (0.0, 0.16, 1.12),
    (0.0, 0.42, 1.13),
    (0.0, 0.66, 1.09),
    (0.0, 0.88, 1.03),
)
# Left side; right mirrors X. Long slender cursorial bird legs!
LEG = {
    "hip_joint": (0.115, 0.16, 1.06),
    "knee": (0.135, -0.04, 0.72),
    "ankle": (0.125, 0.24, 0.34),
    "ball": (0.122, 0.14, 0.048),
    "toe_tip": (0.125, -0.08, 0.028),
}
# Short feathered flightless wings tucked on the flanks (flare wide on Windup/Run!)
WING = {
    "shoulder_joint": (0.165, -0.32, 1.18),
    "elbow": (0.245, -0.12, 1.10),
    "wing_tip": (0.235, 0.10, 1.05),
}

HEAD_STYLE = 1.08


class Warp:
    """Map reference landmarks to recipe proportions."""

    def __init__(self, anatomy):
        self.width = anatomy["body_width_scale"]
        self.legs = anatomy["leg_length_scale"]
        self.neck = anatomy["neck_length_scale"]
        self.head = anatomy["head_scale"] * HEAD_STYLE
        self.crest = anatomy["crest_scale"]
        self.lift = 0.96 * (self.legs - 1.0)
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
            z = point.z + self.lift * max(0.0, point.z - 0.048) / 1.012
            return Vector((point.x * self.width, point.y, z))
        point = self._body(point)
        if region == "neck":
            return self.shoulder + (point - self.shoulder) * self.neck
        if region == "head":
            return self.skull_base + (point + self.head_shift - self.skull_base) * self.head
        return point

    def radius(self, value, region):
        return value * self.head if region == "head" else value


def landmarks(anatomy):
    warp = Warp(anatomy)
    named = {name: warp.point(value, REGION_OF.get(name, "body")) for name, value in MIDLINE.items()}
    for index, value in enumerate(TAIL):
        named[f"tail_{index}"] = warp.point(value, "body")
    for sign, side in ((1, "l"), (-1, "r")):
        for name, (x, y, z) in LEG.items():
            named[f"{name}_{side}"] = warp.point((sign * x, y, z), "leg")
        for name, (x, y, z) in WING.items():
            named[f"{name}_{side}"] = warp.point((sign * x, y, z), "body")
    return named


def bones(anatomy):
    p = landmarks(anatomy)
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["pelvis_tip"]),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck_01": (p["shoulder"], p["neck_mid"]),
        "neck_02": (p["neck_mid"], p["skull_base"]),
        "head": (p["skull_base"], p["beak_tip"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
        "tail_01": (p["tail_0"], p["tail_1"]),
        "tail_02": (p["tail_1"], p["tail_2"]),
        "tail_03": (p["tail_2"], p["tail_3"]),
    }
    for side in ("l", "r"):
        result[f"wing_{side}"] = (p[f"shoulder_joint_{side}"], p[f"elbow_{side}"])
        result[f"forewing_{side}"] = (p[f"elbow_{side}"], p[f"wing_tip_{side}"])
        result[f"thigh_{side}"] = (p[f"hip_joint_{side}"], p[f"knee_{side}"])
        result[f"shin_{side}"] = (p[f"knee_{side}"], p[f"ankle_{side}"])
        result[f"foot_{side}"] = (p[f"ankle_{side}"], p[f"ball_{side}"])
        result[f"toe_{side}"] = (p[f"ball_{side}"], p[f"toe_tip_{side}"])
    return result
