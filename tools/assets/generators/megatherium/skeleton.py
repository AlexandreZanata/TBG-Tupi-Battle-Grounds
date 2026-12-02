"""Half-size anatomical rest skeleton for Megatherium americanum (`megatherium_sloth_v1`).

Authoring space matches the factory standard: +Z up, -Y forward (snout), +X left.
Authored at half size (~1.75 m nose-to-tail model representing a 3.3–3.85 m giant
ground sloth) so shared sculpt voxel, skinning, and quadruped IK constants stay
cleanly calibrated; the generator scales body and rig together to `length_m`.

Proportions follow Megatherium americanum:
- Massive pear-shaped broad hindquarters built for bipedal rearing
- Rising muscular back into hulking, tall gorilla-like shoulders
- Thick conical muscular tripod tail sweeping back and down to brace upright stances
- Long, immensely powerful forelimbs longer than the hind legs, ending in huge
  inward-curled knuckle-walking paws armed with colossal curved sickle claws
- Stout cylindrical bear/sloth skull with small high round ears and blunt muzzle
"""

from mathutils import Vector

from generators.megatherium_family import PARENTS, SEGMENTS  # noqa: F401

MIDLINE = {
    "hip": (0.0, 0.30, 0.56),
    "chest": (0.0, -0.04, 0.65),
    "shoulder": (0.0, -0.34, 0.71),
    "skull_base": (0.0, -0.60, 0.72),
    "snout": (0.0, -0.88, 0.65),
    "jaw_hinge": (0.0, -0.63, 0.62),
    "jaw_tip": (0.0, -0.85, 0.58),
    "tail_base": (0.0, 0.46, 0.45),
    "tail_mid1": (0.0, 0.67, 0.31),
    "tail_mid2": (0.0, 0.85, 0.19),
    "tail_tip": (0.0, 1.00, 0.11),
}
# Left side; right mirrors X. Broad plantigrade hind leg built to support rearing upright.
HIND = {
    "hip_joint": (0.185, 0.30, 0.48),
    "knee": (0.215, 0.21, 0.28),
    "ankle": (0.195, 0.31, 0.12),
    "ball": (0.190, 0.24, 0.032),
    "toe_tip": (0.192, 0.14, 0.018),
}
# Long, heavily muscled gorilla-like forelimb reaching down to broad clawed knuckles.
FORE = {
    "hip_joint": (0.195, -0.32, 0.64),
    "knee": (0.240, -0.23, 0.36),
    "ankle": (0.210, -0.33, 0.135),
    "ball": (0.200, -0.37, 0.040),
    "toe_tip": (0.180, -0.46, 0.022),
}
EAR = ((0.116, -0.605, 0.805), (0.152, -0.592, 0.852))
LIMBS = {"hind": HIND, "fore": FORE}


def landmarks():
    named = {name: Vector(value) for name, value in MIDLINE.items()}
    for sign, side in ((1, "l"), (-1, "r")):
        for limb, joints in LIMBS.items():
            for name, (x, y, z) in joints.items():
                named[f"{limb}_{name}_{side}"] = Vector((sign * x, y, z))
        named[f"ear_base_{side}"] = Vector((sign * EAR[0][0], EAR[0][1], EAR[0][2]))
        named[f"ear_tip_{side}"] = Vector((sign * EAR[1][0], EAR[1][1], EAR[1][2]))
    return named


def bones():
    """Head and tail of every `megatherium_sloth_v1` joint, in authoring space."""
    p = landmarks()
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["hip"] + Vector((0.0, -0.16, 0.04))),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck": (p["shoulder"], p["skull_base"]),
        "head": (p["skull_base"], p["snout"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
        "tail_01": (p["tail_base"], p["tail_mid1"]),
        "tail_02": (p["tail_mid1"], p["tail_mid2"]),
        "tail_03": (p["tail_mid2"], p["tail_tip"]),
    }
    for side in ("l", "r"):
        result[f"ear_{side}"] = (p[f"ear_base_{side}"], p[f"ear_tip_{side}"])
        for limb, names in SEGMENTS.items():
            joints = [p[f"{limb}_{joint}_{side}"] for joint in ("hip_joint", "knee", "ankle", "ball", "toe_tip")]
            for name, head, tail in zip(names, joints, joints[1:]):
                result[f"{name}_{side}"] = (head, tail)
    return result
