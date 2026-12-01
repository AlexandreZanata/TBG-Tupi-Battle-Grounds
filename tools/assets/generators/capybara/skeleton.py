"""Rest skeleton of the capybara, `rodent_quadruped_v1` rig (SR12).

Authoring space matches the theropods: +Z up, -Y forward (snout), +X is the
animal's left. Landmarks are meters for a 1.25 m long adult (shoulder about
0.55 m); the generator scales body and rig together to the recipe length.

Proportions follow the living animal: a barrel body with the rump higher than
the shoulders, short legs (hind longer than fore), a deep blunt muzzle with
eyes, ears and nostrils set high, and no visible tail.
"""

from mathutils import Vector

from generators.capybara_family import PARENTS, SEGMENTS  # noqa: F401  (re-exported)

MIDLINE = {
    "hip": (0.0, 0.30, 0.47),
    "chest": (0.0, 0.00, 0.47),
    "shoulder": (0.0, -0.27, 0.45),
    "skull_base": (0.0, -0.44, 0.52),
    "snout": (0.0, -0.75, 0.45),
    "jaw_hinge": (0.0, -0.53, 0.42),
    "jaw_tip": (0.0, -0.715, 0.385),
}
# Left side; the right side mirrors X. Hind limb: hip, stifle, hock, sole, toe tips.
HIND = {
    "hip_joint": (0.105, 0.30, 0.38),
    "knee": (0.125, 0.19, 0.24),
    "ankle": (0.118, 0.355, 0.110),
    "ball": (0.112, 0.235, 0.024),
    "toe_tip": (0.114, 0.160, 0.014),
}
# Fore limb: shoulder, elbow, wrist, palm, toe tips.
FORE = {
    "hip_joint": (0.100, -0.25, 0.35),
    "knee": (0.112, -0.17, 0.205),
    "ankle": (0.104, -0.235, 0.075),
    "ball": (0.102, -0.275, 0.020),
    "toe_tip": (0.104, -0.330, 0.012),
}
EAR = ((0.066, -0.465, 0.590), (0.080, -0.452, 0.628))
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
    """Head and tail of every `rodent_quadruped_v1` joint, in authoring space."""
    p = landmarks()
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["hip"] + Vector((0.0, -0.16, 0.02))),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck": (p["shoulder"], p["skull_base"]),
        "head": (p["skull_base"], p["snout"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
    }
    for side in ("l", "r"):
        result[f"ear_{side}"] = (p[f"ear_base_{side}"], p[f"ear_tip_{side}"])
        for limb, names in SEGMENTS.items():
            joints = [p[f"{limb}_{joint}_{side}"] for joint in ("hip_joint", "knee", "ankle", "ball", "toe_tip")]
            for name, head, tail in zip(names, joints, joints[1:]):
                result[f"{name}_{side}"] = (head, tail)
    return result
