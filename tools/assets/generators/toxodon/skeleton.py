"""Rest skeleton of the toxodon, `ungulate_quadruped_v1` rig (SR13).

Authoring space matches the other creatures: +Z up, -Y forward (snout), +X
is the animal's left. Landmarks are authored at half size (a 1.45 m model of
a 2.9 m animal) so the shared sculpt voxel, skin membership and joint spread
constants keep the scale they were tuned at; the generator scales body and
rig together to the recipe length.

Proportions follow reconstructions of Toxodon platensis: a massive barrel
body with the withers above the rump, short columnar legs on three-toed
feet, a big head carried low with a very broad, blunt, square muzzle, small
eyes and ears set high, and a short thin tail. No horns.
"""

from mathutils import Vector

from generators.toxodon_family import PARENTS, SEGMENTS  # noqa: F401  (re-exported)

MIDLINE = {
    "hip": (0.0, 0.44, 0.58),
    "chest": (0.0, 0.02, 0.62),
    "shoulder": (0.0, -0.30, 0.63),
    "skull_base": (0.0, -0.50, 0.590),
    "snout": (0.0, -0.845, 0.450),
    "jaw_hinge": (0.0, -0.540, 0.470),
    "jaw_tip": (0.0, -0.810, 0.370),
    "tail_base": (0.0, 0.60, 0.575),
    "tail_mid": (0.0, 0.665, 0.495),
    "tail_tip": (0.0, 0.695, 0.385),
}
# Left side; the right side mirrors X. Hind limb: hip, stifle, hock, sole, toe tips.
HIND = {
    "hip_joint": (0.150, 0.44, 0.50),
    "knee": (0.165, 0.37, 0.31),
    "ankle": (0.160, 0.45, 0.130),
    "ball": (0.155, 0.405, 0.026),
    "toe_tip": (0.157, 0.355, 0.012),
}
# Fore limb: shoulder, elbow, wrist, palm, toe tips.
FORE = {
    "hip_joint": (0.150, -0.28, 0.50),
    "knee": (0.160, -0.235, 0.300),
    "ankle": (0.155, -0.275, 0.120),
    "ball": (0.152, -0.310, 0.026),
    "toe_tip": (0.154, -0.358, 0.012),
}
EAR = ((0.100, -0.520, 0.700), (0.122, -0.506, 0.748))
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
    """Head and tail of every `ungulate_quadruped_v1` joint, in authoring space."""
    p = landmarks()
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["hip"] + Vector((0.0, -0.16, 0.02))),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck": (p["shoulder"], p["skull_base"]),
        "head": (p["skull_base"], p["snout"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
        "tail_01": (p["tail_base"], p["tail_mid"]),
        "tail_02": (p["tail_mid"], p["tail_tip"]),
    }
    for side in ("l", "r"):
        result[f"ear_{side}"] = (p[f"ear_base_{side}"], p[f"ear_tip_{side}"])
        for limb, names in SEGMENTS.items():
            joints = [p[f"{limb}_{joint}_{side}"] for joint in ("hip_joint", "knee", "ankle", "ball", "toe_tip")]
            for name, head, tail in zip(names, joints, joints[1:]):
                result[f"{name}_{side}"] = (head, tail)
    return result
