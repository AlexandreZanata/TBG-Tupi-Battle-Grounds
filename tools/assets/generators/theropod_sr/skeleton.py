"""Anatomical rest skeleton for the Stylized Realism light theropod (ART-002, ART-005).

Authoring space matches the v1 loft: +Z up, -Y forward (snout), +X is the
animal's left. Landmarks are meters for the 1.8 m reference animal; the
generator scales the finished body and rig together to the recipe height.

Proportions follow a large dromaeosaurid-like build: deep chest, tibia longer
than the femur, short metatarsus, raised second toe and a stiff tail. The
mount stylization (head about 15% larger, neck carried higher) is recorded in
docs/assets/SR-ANATOMY.md and is not a reconstruction claim.
"""

from mathutils import Vector

MIDLINE = {
    "hip": (0.0, 0.30, 1.12),
    "pelvis_tip": (0.0, 0.10, 1.13),
    "chest": (0.0, -0.10, 1.16),
    "shoulder": (0.0, -0.40, 1.17),
    "neck_mid": (0.0, -0.58, 1.37),
    "skull_base": (0.0, -0.70, 1.56),
    "snout": (0.0, -1.19, 1.50),
    "jaw_hinge": (0.0, -0.775, 1.50),
    "jaw_tip": (0.0, -1.16, 1.445),
}
REGION_OF = {"neck_mid": "neck", "skull_base": "neck", "snout": "head", "jaw_hinge": "head", "jaw_tip": "head"}
TAIL = (
    (0.0, 0.30, 1.12),
    (0.0, 0.64, 1.15),
    (0.0, 0.98, 1.14),
    (0.0, 1.33, 1.11),
    (0.0, 1.68, 1.07),
    (0.0, 2.03, 1.03),
    (0.0, 2.37, 1.00),
)
# Left side; the right side mirrors X.
LEG = {
    "hip_joint": (0.135, 0.30, 1.04),
    "knee": (0.175, 0.06, 0.665),
    "ankle": (0.165, 0.43, 0.255),
    "ball": (0.158, 0.315, 0.050),
    "toe_tip": (0.166, 0.110, 0.030),
}
ARM = {
    "glenoid": (0.125, -0.39, 1.035),
    "elbow": (0.180, -0.25, 0.815),
    "wrist": (0.170, -0.47, 0.800),
    "hand_tip": (0.150, -0.585, 0.690),
}


# Mount stylization: the head reads about 8% larger than the reference masses.
HEAD_STYLE = 1.08


class Warp:
    """Map reference-space points of one body region to the recipe proportions."""

    def __init__(self, anatomy):
        self.width = anatomy["body_width_scale"]
        self.legs = anatomy["leg_length_scale"]
        self.neck = anatomy["neck_length_scale"]
        self.head = anatomy["head_scale"] * HEAD_STYLE
        self.tail = anatomy["tail_length_scale"]
        self.lift = 0.92 * (self.legs - 1.0)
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
            # Long bones stretch below the hip; ground contact stays on the ground.
            z = point.z + self.lift * max(0.0, point.z - 0.05) / 0.99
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
    """Head and tail of every `theropod_light_v1` joint, in authoring space."""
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
