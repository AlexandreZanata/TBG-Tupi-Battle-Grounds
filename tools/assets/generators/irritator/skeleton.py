"""Anatomical rest skeleton for the Stylized Realism Irritator challengeri river predator.

Authoring space matches the factory standard: +Z up, -Y forward (snout), +X is
the animal's left. Reference landmarks are authored in meters for a 2.05 m tall
predator (ground to dorsal crest); the generator scales body and rig together to
the recipe `height_m`.

Proportions follow Irritator challengeri (Araripe Basin, Brazil):
- Elongated, narrow crocodilian fishing snout with flared rosette tip
- Swept sagittal cranial crest above the brow
- Graceful S-curved neck and lean athletic spinosaurid torso crowned by a
  sculpted neural dorsal sail continuing into a tall paddle-like swimming tail
- Strong muscular forelimbs reaching forward to wield oversized hooked fishing claws
- Agile semi-aquatic hind limbs on broad three-toed riverbank feet
"""

from mathutils import Vector

MIDLINE = {
    "hip": (0.0, 0.34, 1.18),
    "pelvis_tip": (0.0, 0.10, 1.21),
    "chest": (0.0, -0.14, 1.24),
    "shoulder": (0.0, -0.50, 1.26),
    "neck_mid": (0.0, -0.78, 1.54),
    "skull_base": (0.0, -1.02, 1.78),
    "snout": (0.0, -1.68, 1.72),
    "jaw_hinge": (0.0, -1.06, 1.67),
    "jaw_tip": (0.0, -1.66, 1.63),
}
REGION_OF = {
    "neck_mid": "neck",
    "skull_base": "neck",
    "snout": "head",
    "jaw_hinge": "head",
    "jaw_tip": "head",
}
TAIL = (
    (0.0, 0.34, 1.18),
    (0.0, 0.78, 1.20),
    (0.0, 1.24, 1.18),
    (0.0, 1.70, 1.14),
    (0.0, 2.16, 1.09),
    (0.0, 2.60, 1.04),
    (0.0, 3.00, 1.00),
)
# Left side; right mirrors X.
LEG = {
    "hip_joint": (0.148, 0.34, 1.12),
    "knee": (0.186, 0.06, 0.72),
    "ankle": (0.175, 0.44, 0.28),
    "ball": (0.172, 0.32, 0.052),
    "toe_tip": (0.178, 0.06, 0.028),
}
# Powerful spinosaurid fishing forelimbs (dramatically larger than Carnotaurus!).
ARM = {
    "glenoid": (0.158, -0.49, 1.08),
    "elbow": (0.220, -0.41, 0.85),
    "wrist": (0.206, -0.63, 0.75),
    "hand_tip": (0.184, -0.76, 0.66),
}

HEAD_STYLE = 1.04


class Warp:
    """Map reference-space points of one body region to the recipe proportions."""

    def __init__(self, anatomy):
        self.width = anatomy["body_width_scale"]
        self.legs = anatomy["leg_length_scale"]
        self.neck = anatomy["neck_length_scale"]
        self.head = anatomy["head_scale"] * HEAD_STYLE
        self.tail = anatomy["tail_length_scale"]
        self.sail = anatomy["sail_height_scale"]
        self.lift = 1.04 * (self.legs - 1.0)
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
            z = point.z + self.lift * max(0.0, point.z - 0.050) / 1.070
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
    """Head and tail of every `irritator_spinosaur_v1` joint, in authoring space."""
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
