"""Rest skeleton of the Ankylosaurus Tank Mount (`ankylosaurus_tank_v1`).

Authoring space matches every other creature: +Z up, -Y forward (beak), +X left.
Authored at half size (~1.85 m authoring -> 3.70 m final length at scale = 2.0)
so shared sculpt voxel and skinning constants remain in their calibrated sweet spot.

Proportions follow a heavily armored living-fortress ankylosaurid:
- Wide, low armored triangular skull with 4 corner horns and blunt herbivore beak
- Contoured saddle waist along `spine_01` (rider boots sit cleanly ~0.60 m off ground)
- Massive flaring armored shoulder and pelvic carapaces fore and aft of the rider's legs
- Four thick columnar reptilian legs with broad elephantine feet
- Three-joint armored tail ending in an unmistakable massive twin-lobed bony war club
"""

from mathutils import Vector

from generators.ankylosaurus_family import PARENTS, SEGMENTS  # noqa: F401

MIDLINE = {
    "hip": (0.0, 0.28, 0.44),
    "chest": (0.0, -0.02, 0.48),
    "shoulder": (0.0, -0.32, 0.44),
    "skull_base": (0.0, -0.50, 0.41),
    "snout": (0.0, -0.78, 0.35),
    "jaw_hinge": (0.0, -0.54, 0.33),
    "jaw_tip": (0.0, -0.74, 0.30),
    "tail_base": (0.0, 0.38, 0.42),
    "tail_mid": (0.0, 0.66, 0.37),
    "tail_club_neck": (0.0, 0.90, 0.34),
    "tail_tip": (0.0, 1.08, 0.34),
}

# Left side (+X); right side mirrors X.
HIND = {
    "hip_joint": (0.145, 0.28, 0.41),
    "knee": (0.165, 0.22, 0.24),
    "ankle": (0.160, 0.29, 0.11),
    "ball": (0.155, 0.25, 0.024),
    "toe_tip": (0.157, 0.195, 0.012),
}

FORE = {
    "hip_joint": (0.150, -0.30, 0.39),
    "knee": (0.168, -0.25, 0.23),
    "ankle": (0.160, -0.29, 0.105),
    "ball": (0.155, -0.325, 0.024),
    "toe_tip": (0.157, -0.375, 0.012),
}

LIMBS = {"hind": HIND, "fore": FORE}


def landmarks():
    named = {name: Vector(value) for name, value in MIDLINE.items()}
    for sign, side in ((1, "l"), (-1, "r")):
        for limb, joints in LIMBS.items():
            for name, (x, y, z) in joints.items():
                named[f"{limb}_{name}_{side}"] = Vector((sign * x, y, z))
    return named


def bones():
    """Head and tail of every `ankylosaurus_tank_v1` bone in authoring space."""
    p = landmarks()
    result = {
        "root": (Vector((0.0, 0.0, 0.0)), Vector((0.0, 0.10, 0.0))),
        "pelvis": (p["hip"], p["hip"] + Vector((0.0, -0.15, 0.02))),
        "spine_01": (p["hip"], p["chest"]),
        "spine_02": (p["chest"], p["shoulder"]),
        "neck": (p["shoulder"], p["skull_base"]),
        "head": (p["skull_base"], p["snout"]),
        "jaw": (p["jaw_hinge"], p["jaw_tip"]),
        "tail_01": (p["tail_base"], p["tail_mid"]),
        "tail_02": (p["tail_mid"], p["tail_club_neck"]),
        "tail_03": (p["tail_club_neck"], p["tail_tip"]),
    }
    for side in ("l", "r"):
        for limb, names in SEGMENTS.items():
            joints = [p[f"{limb}_{joint}_{side}"] for joint in ("hip_joint", "knee", "ankle", "ball", "toe_tip")]
            for name, head, tail in zip(names, joints, joints[1:]):
                result[f"{name}_{side}"] = (head, tail)
    return result
