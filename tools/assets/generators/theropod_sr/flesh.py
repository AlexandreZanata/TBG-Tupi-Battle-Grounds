"""Anatomical masses of the light theropod as signed-distance primitives (ART-002).

Each mass is placed from the reference skeleton (skeleton.py), carries the
joints that move it, and belongs to a group so that skin weights never jump
between, for example, a hand and the chest. Muscle bulges scale with the
recipe's `muscle_definition`; the runtime mesh is always generated from the
template's canonical definition so every variant keeps the same topology.
"""

from generators.sculpt.sdf import Prim
from .skeleton import LEG, TAIL, Warp

CANONICAL_DEFINITION = 0.5
# Mouth line at the corner and at the tip; the cut and both lips derive from it.
MOUTH = ((0.0, -0.805, 1.478), (0.0, -1.26, 1.462))
MOUTH_HALF_GAP = 0.0075
MUSCLE = {"muscle": True}


def _cone(warp, region, a, b, r1, r2, **options):
    return Prim("cone", tuple(warp.point(a, region)), tuple(warp.point(b, region)),
                warp.radius(r1, region), warp.radius(r2, region), **options)


def _blob(warp, region, center, radii, **options):
    scale = warp.head if region == "head" else 1.0
    radii = (radii[0] * scale * warp.width, radii[1] * scale, radii[2] * scale)
    return Prim("ellipsoid", tuple(warp.point(center, region)), radii=radii, **options)


def _muscle(prim, definition):
    """Stronger definition: larger bulges with tighter blends."""
    if prim.tags.get("muscle"):
        grow = 1.0 + 0.18 * (definition - CANONICAL_DEFINITION)
        prim.r1 *= grow
        prim.r2 *= grow
        prim.radii = tuple(value * grow for value in prim.radii)
        prim.k *= 1.0 - 0.6 * (definition - CANONICAL_DEFINITION)
    return prim


def _tail(warp):
    radii = (0.165, 0.130, 0.098, 0.072, 0.050, 0.031, 0.012)
    # Near-zero blends: collinear segments meet without beads at the joints.
    return [
        _cone(warp, "tail", TAIL[index], TAIL[index + 1], radii[index], radii[index + 1], aspect=(1.2, 0.85),
              k=0.006, bones=(f"tail_{index + 1:02}",))
        for index in range(6)
    ]


def _torso(warp):
    return [
        _blob(warp, "body", (0, -0.13, 1.075), (0.215, 0.34, 0.285), axis=(0, -1, -0.06), k=0.07,
              bones=("spine_01", "spine_02")),
        _blob(warp, "body", (0, 0.10, 1.02), (0.195, 0.26, 0.230), k=0.08, bones=("spine_01", "pelvis")),
        _blob(warp, "body", (0, 0.31, 1.14), (0.155, 0.25, 0.170), k=0.06, bones=("pelvis",)),
        _blob(warp, "body", (0, -0.37, 1.09), (0.165, 0.17, 0.185), k=0.06, bones=("spine_02",)),
        _cone(warp, "body", (0, -0.30, 1.31), (0, 0.48, 1.27), 0.050, 0.055, aspect=(1.0, 1.5), k=0.07,
              bones=("spine_02", "spine_01", "pelvis")),
        _blob(warp, "body", (0, 0.56, 1.13), (0.135, 0.24, 0.150), k=0.06, bones=("pelvis", "tail_01"),
              tags=MUSCLE),
    ]


def _neck(warp):
    return [
        _cone(warp, "neck", (0, -0.35, 1.15), (0, -0.585, 1.375), 0.175, 0.110, aspect=(1.12, 0.92), k=0.05,
              bones=("neck_01",)),
        _cone(warp, "neck", (0, -0.585, 1.375), (0, -0.715, 1.55), 0.110, 0.092, aspect=(1.10, 0.90), k=0.02,
              bones=("neck_02",)),
        _cone(warp, "neck", (0, -0.30, 1.28), (0, -0.67, 1.60), 0.102, 0.064, aspect=(1.0, 0.92), k=0.05,
              bones=("neck_01", "neck_02"), tags=MUSCLE),
        _cone(warp, "neck", (0, -0.40, 1.07), (0, -0.66, 1.40), 0.110, 0.065, aspect=(1.0, 0.85), k=0.05,
              bones=("neck_01", "neck_02")),
        # Subtle prehistoric dorsal protofeather/quill crest along the nape and crown.
        _cone(warp, "neck", (0, -0.36, 1.32), (0, -0.68, 1.635), 0.036, 0.024, aspect=(0.55, 1.45), k=0.03,
              bones=("neck_01", "neck_02"), tags=MUSCLE),
    ]


def _head(warp):
    head = [
        _blob(warp, "head", (0, -0.80, 1.585), (0.102, 0.140, 0.104), k=0.035, bones=("head",)),
        _cone(warp, "head", (0, -0.84, 1.548), (0, -1.17, 1.500), 0.086, 0.038, aspect=(1.12, 0.82), k=0.04,
              bones=("head",)),
        _cone(warp, "head", (0, -0.86, 1.628), (0, -1.10, 1.556), 0.036, 0.021, aspect=(1.0, 1.6), k=0.035,
              bones=("head",)),
        _cone(warp, "head", (0, -0.79, 1.430), (0, -1.155, 1.452), 0.060, 0.022, aspect=(1.0, 0.92), k=0.012,
              bones=("jaw",), group="jaw"),
        _cone(warp, "head", (0, -0.78, 1.425), (0, -0.62, 1.33), 0.045, 0.070, k=0.05,
              bones=("jaw", "neck_02"), group="jaw"),
    ]
    for sign in (1, -1):
        head += [
            _blob(warp, "head", (sign * 0.064, -0.770, 1.555), (0.050, 0.080, 0.070), k=0.03,
                  bones=("head",), tags=MUSCLE),
            _blob(warp, "head", (sign * 0.056, -0.872, 1.635), (0.034, 0.065, 0.024), axis=(0, -1, -0.25),
                  k=0.025, bones=("head",)),
            _blob(warp, "head", (sign * 0.066, -0.887, 1.598), (0.027, 0.027, 0.027), k=0.005, bones=("head",),
                  tags={"eye": sign}),
        ]
    return head


def _mouth(warp):
    cuts = [
        _cone(warp, "head", MOUTH[0], MOUTH[1], MOUTH_HALF_GAP, MOUTH_HALF_GAP, aspect=(1.0, 12.0), k=0.004,
              subtract=True, tags={"mouth": True}),
    ]
    for sign in (1, -1):
        cuts.append(_blob(warp, "head", (sign * 0.030, -1.140, 1.530), (0.009, 0.016, 0.008), k=0.006,
                          subtract=True))
    return cuts


def _leg(warp, sign, side):
    joint = {name: (sign * x, y, z) for name, (x, y, z) in LEG.items()}

    def at(name, dx=0.0, dy=0.0, dz=0.0):
        x, y, z = joint[name]
        return (x + sign * dx, y + dy, z + dz)

    group = f"leg_{side}"

    def cone(a, b, r1, r2, bones, **options):
        return _cone(warp, "leg", a, b, r1, r2, bones=bones, group=group, **options)

    def blob(center, radii, bones, **options):
        return _blob(warp, "leg", center, radii, bones=bones, group=group, **options)

    thigh, shin, foot, toe = (f"{name}_{side}" for name in ("thigh", "shin", "foot", "toe"))
    femur = tuple(b - a for a, b in zip(LEG["hip_joint"], LEG["knee"]))
    tibia = tuple(b - a for a, b in zip(LEG["knee"], LEG["ankle"]))
    return [
        cone(at("hip_joint", -0.02, 0.02, 0.04), at("knee", 0.0, 0.01, 0.015), 0.195, 0.095, (thigh,),
             aspect=(1.0, 0.78), k=0.06, root=True, tags=MUSCLE),
        blob(at("hip_joint", 0.035, -0.08, -0.12), (0.070, 0.200, 0.110), (thigh,),
             axis=(sign * femur[0], femur[1], femur[2]), k=0.05, tags=MUSCLE),
        cone(at("hip_joint", -0.075, 0.44, 0.06), at("hip_joint", 0.005, -0.03, -0.11), 0.090, 0.070,
             ("tail_01", "pelvis", thigh), k=0.06, root=True, tags=MUSCLE),
        blob(at("knee"), (0.074, 0.074, 0.074), (thigh, shin), k=0.03),
        cone(at("knee"), at("ankle"), 0.080, 0.046, (shin,), aspect=(1.0, 0.85), k=0.03),
        blob(at("knee", -0.002, 0.155, -0.13), (0.058, 0.140, 0.070), (shin,),
             axis=(sign * tibia[0], tibia[1], tibia[2]), k=0.04, tags=MUSCLE),
        blob(at("ankle"), (0.051, 0.051, 0.051), (shin, foot), k=0.025),
        cone(at("ankle"), at("ball"), 0.048, 0.042, (foot,), aspect=(0.9, 1.2), k=0.025),
        blob(at("ball", 0.002, -0.010, -0.008), (0.052, 0.055, 0.032), (foot, toe), k=0.02),
        cone(at("ball", 0.0, -0.015, -0.010), at("ball", 0.004, -0.115, -0.017), 0.031, 0.024, (toe,),
             aspect=(0.8, 1.0), k=0.012),
        cone(at("ball", 0.004, -0.115, -0.017), at("toe_tip", 0.0, 0.025, -0.003), 0.024, 0.019, (toe,),
             aspect=(0.8, 1.0), k=0.010, tags={"claw": "toe3"}),
        cone(at("ball", 0.018, -0.005, -0.010), at("ball", 0.067, -0.170, -0.025), 0.029, 0.017, (toe,),
             aspect=(0.8, 1.0), k=0.012, tags={"claw": "toe4"}),
        cone(at("ball", -0.018, -0.005, 0.000), at("ball", -0.046, -0.100, 0.036), 0.029, 0.021, (toe,),
             k=0.012, tags={"claw": "sickle"}),
        cone(at("ankle", -0.023, -0.065, -0.150), at("ankle", -0.043, -0.100, -0.185), 0.016, 0.010, (foot,),
             k=0.010, tags={"claw": "hallux"}),
    ]


def _arm(warp, sign, side):
    def at(x, y, z):
        return (sign * x, y, z)

    group = f"arm_{side}"
    arm, forearm, hand = (f"{name}_{side}" for name in ("arm", "forearm", "hand"))

    def cone(a, b, r1, r2, bones, **options):
        return _cone(warp, "body", at(*a), at(*b), r1, r2, bones=bones, group=group, **options)

    def blob(center, radii, bones, **options):
        return _blob(warp, "body", at(*center), radii, bones=bones, group=group, **options)

    return [
        blob((0.135, -0.385, 1.045), (0.062, 0.082, 0.078), (arm, "spine_02"), k=0.04, root=True, tags=MUSCLE),
        cone((0.125, -0.39, 1.035), (0.180, -0.25, 0.815), 0.060, 0.037, (arm,), aspect=(1.0, 0.85),
             k=0.03, root=True),
        blob((0.160, -0.335, 0.950), (0.042, 0.088, 0.048), (arm,), axis=(sign * 0.25, 0.6, -1.0), k=0.03,
             tags=MUSCLE),
        cone((0.180, -0.25, 0.815), (0.170, -0.47, 0.800), 0.037, 0.027, (forearm,), aspect=(1.0, 0.85),
             k=0.02),
        cone((0.170, -0.47, 0.800), (0.163, -0.530, 0.752), 0.027, 0.020, (hand,), aspect=(1.0, 0.7),
             k=0.015),
        cone((0.157, -0.528, 0.755), (0.141, -0.572, 0.700), 0.0140, 0.0090, (hand,), k=0.008,
             tags={"claw": "finger"}),
        cone((0.163, -0.535, 0.752), (0.155, -0.598, 0.685), 0.0140, 0.0090, (hand,), k=0.008,
             tags={"claw": "finger"}),
        cone((0.170, -0.528, 0.755), (0.178, -0.583, 0.695), 0.0130, 0.0085, (hand,), k=0.008,
             tags={"claw": "finger"}),
    ]


def primitives(anatomy, definition=CANONICAL_DEFINITION):
    """Union masses first, then the mouth and nostril cuts."""
    warp = Warp(anatomy)
    prims = _tail(warp) + _torso(warp) + _neck(warp) + _head(warp)
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _leg(warp, sign, side) + _arm(warp, sign, side)
    prims = [_muscle(prim, definition) for prim in prims]
    return prims + _mouth(warp)
