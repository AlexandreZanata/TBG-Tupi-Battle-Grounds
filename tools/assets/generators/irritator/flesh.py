"""Anatomical masses of Irritator challengeri as signed-distance primitives.

Signature Brazilian spinosaurid silhouette built directly into the SDF:
- Elongated, laterally narrow crocodilian fishing snout with subtle sub-rostral
  fishing notch and flared terminal grasping rosette
- Swept triangular sagittal cranial crest crowning the brow and nasal bridge
- Dramatic arched dorsal neural sail rising along the spine and sweeping into
  a tall, laterally compressed paddle-like swimming tail
- Powerful muscular fishing forelimbs with three splayed fingers carrying huge
  hooked keratin fishing claws
- Agile semi-aquatic hind limbs and spreading three-toed riverbank feet
"""

from generators.sculpt.sdf import Prim

from .skeleton import ARM, LEG, TAIL, Warp

CANONICAL_DEFINITION = 0.5
# Long narrow crocodilian mouth seam stopping cleanly behind the rounded rosette tip.
MOUTH = ((0.0, -1.08, 1.685), (0.0, -1.705, 1.662))
MOUTH_HALF_GAP = 0.0062
MUSCLE = {"muscle": True}


def _cone(warp, region, a, b, r1, r2, **options):
    return Prim(
        "cone",
        tuple(warp.point(a, region)),
        tuple(warp.point(b, region)),
        warp.radius(r1, region),
        warp.radius(r2, region),
        **options,
    )


def _blob(warp, region, center, radii, **options):
    scale = warp.head if region == "head" else 1.0
    radii = (radii[0] * scale * warp.width, radii[1] * scale, radii[2] * scale)
    return Prim("ellipsoid", tuple(warp.point(center, region)), radii=radii, **options)


def _muscle(prim, definition):
    if prim.tags.get("muscle"):
        grow = 1.0 + 0.16 * (definition - CANONICAL_DEFINITION)
        prim.r1 *= grow
        prim.r2 *= grow
        prim.radii = tuple(value * grow for value in prim.radii)
        prim.k *= 1.0 - 0.55 * (definition - CANONICAL_DEFINITION)
    return prim


def _tail(warp):
    """Muscular laterally flattened swimming paddle tail with continuous dorsal fin keel."""
    radii = (0.185, 0.152, 0.122, 0.094, 0.068, 0.044, 0.018)
    prims = [
        _cone(
            warp,
            "tail",
            TAIL[index],
            TAIL[index + 1],
            radii[index],
            radii[index + 1],
            aspect=(1.42, 0.72),
            k=0.010,
            bones=(f"tail_{index + 1:02}",),
        )
        for index in range(6)
    ]
    # Tall laterally compressed swimming tail fin along upper tail_01..tail_05.
    fin_heights = (0.19, 0.22, 0.21, 0.18, 0.13, 0.06)
    sail_s = warp.sail
    for index in range(5):
        y0, z0 = TAIL[index][1], TAIL[index][2]
        y1, z1 = TAIL[index + 1][1], TAIL[index + 1][2]
        h0 = fin_heights[index] * sail_s
        h1 = fin_heights[index + 1] * sail_s
        prims.append(
            _cone(
                warp,
                "tail",
                (0.0, y0, z0 + radii[index] * 0.65 + h0 * 0.45),
                (0.0, y1, z1 + radii[index + 1] * 0.65 + h1 * 0.45),
                max(0.028, h0 * 0.55),
                max(0.022, h1 * 0.55),
                aspect=(1.20, 0.24),
                k=0.032,
                bones=(f"tail_{index + 1:02}",),
                tags={"sail": True},
            )
        )
    return prims


def _torso_and_sail(warp):
    """Lean semi-aquatic torso crowned by the signature arched spinosaurid dorsal sail."""
    sail_s = warp.sail
    prims = [
        # Deep streamlined chest & ribcage
        _blob(
            warp,
            "body",
            (0.0, -0.22, 1.13),
            (0.215, 0.39, 0.305),
            axis=(0, -1, -0.04),
            k=0.08,
            bones=("spine_01", "spine_02"),
        ),
        # Muscular mid-back
        _blob(
            warp,
            "body",
            (0.0, 0.14, 1.12),
            (0.205, 0.32, 0.280),
            k=0.08,
            bones=("spine_01", "pelvis"),
        ),
        # Strong pelvic girdle
        _blob(
            warp,
            "body",
            (0.0, 0.38, 1.20),
            (0.182, 0.28, 0.195),
            k=0.07,
            bones=("pelvis",),
        ),
        # Broad shoulder / pectoral girdle driving the massive fishing arms
        _blob(
            warp,
            "body",
            (0.0, -0.47, 1.15),
            (0.208, 0.23, 0.225),
            k=0.07,
            bones=("spine_02",),
            tags=MUSCLE,
        ),
        # Caudofemoralis tail-base muscle
        _blob(
            warp,
            "body",
            (0.0, 0.66, 1.19),
            (0.160, 0.29, 0.185),
            k=0.07,
            bones=("pelvis", "tail_01"),
            tags=MUSCLE,
        ),
    ]
    # Iconic arched neural dorsal sail anchored solidly DEEP inside the spine/torso
    # (zero gap/hole underneath!) sweeping smoothly from shoulders into the swimming tail fin.
    sail_ribs = (
        (-0.56, 1.38 + 0.04 * sail_s, 0.036, 0.14, 0.18 * sail_s, ("spine_02",)),
        (-0.36, 1.44 + 0.09 * sail_s, 0.038, 0.18, 0.28 * sail_s, ("spine_02",)),
        (-0.12, 1.46 + 0.13 * sail_s, 0.038, 0.21, 0.34 * sail_s, ("spine_01", "spine_02")),
        (0.14, 1.47 + 0.15 * sail_s, 0.038, 0.22, 0.36 * sail_s, ("spine_01",)),
        (0.38, 1.44 + 0.11 * sail_s, 0.036, 0.19, 0.31 * sail_s, ("pelvis",)),
        (0.60, 1.38 + 0.07 * sail_s, 0.034, 0.17, 0.24 * sail_s, ("pelvis", "tail_01")),
    )
    for sy, sz, rx, ry, rz, bones in sail_ribs:
        prims.append(
            _blob(
                warp,
                "body",
                (0.0, sy, sz),
                (rx, ry, rz),
                k=0.068,
                bones=bones,
                tags={"sail": True},
            )
        )
    # Continuous solid dorsal sail base & crest ridge uniting torso and neural spines seamlessly.
    prims.append(
        _cone(
            warp,
            "body",
            (0.0, -0.54, 1.39 + 0.06 * sail_s),
            (0.0, 0.62, 1.40 + 0.09 * sail_s),
            0.056,
            0.052,
            aspect=(3.2, 0.85),
            k=0.072,
            bones=("spine_02", "spine_01", "pelvis"),
            tags={"sail": True},
        )
    )
    return prims


def _neck(warp):
    """Graceful S-curved muscular heron/spinosaurid fishing neck."""
    return [
        _cone(
            warp,
            "neck",
            (0.0, -0.46, 1.24),
            (0.0, -0.78, 1.54),
            0.182,
            0.130,
            aspect=(1.15, 0.86),
            k=0.06,
            bones=("neck_01",),
        ),
        _cone(
            warp,
            "neck",
            (0.0, -0.78, 1.54),
            (0.0, -1.03, 1.77),
            0.130,
            0.108,
            aspect=(1.12, 0.84),
            k=0.035,
            bones=("neck_02",),
        ),
        # Dorsal neck ridge leading gracefully into the cranial crest
        _cone(
            warp,
            "neck",
            (0.0, -0.46, 1.42),
            (0.0, -1.00, 1.86),
            0.092,
            0.058,
            aspect=(1.15, 0.72),
            k=0.05,
            bones=("neck_01", "neck_02"),
            tags=MUSCLE,
        ),
        # Sleek throat & gullet sweep
        _cone(
            warp,
            "neck",
            (0.0, -0.50, 1.09),
            (0.0, -0.98, 1.58),
            0.122,
            0.076,
            aspect=(1.0, 0.84),
            k=0.05,
            bones=("neck_01", "neck_02"),
        ),
    ]


def _head(warp):
    """Elongated crocodilian spinosaurid skull, flared terminal rosette, and sagittal crest."""
    head = [
        # Streamlined narrow cranium
        _blob(warp, "head", (0.0, -1.08, 1.79), (0.114, 0.145, 0.118), k=0.038, bones=("head",)),
        # Long, narrow crocodilian upper rostrum
        _cone(
            warp,
            "head",
            (0.0, -1.12, 1.760),
            (0.0, -1.615, 1.705),
            0.096,
            0.052,
            aspect=(1.02, 0.72),
            k=0.035,
            bones=("head",),
        ),
        # Flared spinosaurid terminal fishing rosette at the snout tip!
        _blob(warp, "head", (0.0, -1.668, 1.702), (0.052, 0.068, 0.048), k=0.025, bones=("head",)),
        # Swept triangular sagittal cranial crest rising proudly above eyes and nasals!
        _cone(
            warp,
            "head",
            (0.0, -1.02, 1.915),
            (0.0, -1.36, 1.835),
            0.056,
            0.032,
            aspect=(1.85, 0.38),
            k=0.028,
            bones=("head",),
            tags={"crest": True},
        ),
        _blob(
            warp,
            "head",
            (0.0, -1.13, 1.955),
            (0.024, 0.135, 0.066),
            axis=(0, -1, -0.26),
            k=0.024,
            bones=("head",),
            tags={"crest": True},
        ),
        # Slender crocodile lower jaw matching the long rostrum
        _cone(
            warp,
            "head",
            (0.0, -1.06, 1.638),
            (0.0, -1.625, 1.630),
            0.072,
            0.035,
            aspect=(0.86, 0.80),
            k=0.015,
            bones=("jaw",),
            group="jaw",
        ),
        # Flared lower jaw rosette chin tip
        _blob(
            warp,
            "head",
            (0.0, -1.655, 1.632),
            (0.042, 0.050, 0.034),
            k=0.016,
            bones=("jaw",),
            group="jaw",
        ),
        # Throat/jaw hinge transition
        _cone(
            warp,
            "head",
            (0.0, -1.04, 1.63),
            (0.0, -0.88, 1.54),
            0.062,
            0.086,
            k=0.045,
            bones=("jaw", "neck_02"),
            group="jaw",
        ),
    ]
    for sign in (1, -1):
        head += [
            # Strong temporal jaw-closing muscle
            _blob(
                warp,
                "head",
                (sign * 0.078, -1.05, 1.75),
                (0.052, 0.085, 0.074),
                k=0.028,
                bones=("head",),
                tags=MUSCLE,
            ),
            # Sharp overhanging lacrimal brow crest over the predatory eye
            _blob(
                warp,
                "head",
                (sign * 0.068, -1.17, 1.852),
                (0.034, 0.072, 0.028),
                axis=(0, -1, -0.15),
                k=0.020,
                bones=("head",),
                tags={"crest": True},
            ),
            # Forward-set golden crocodilian eye
            _blob(
                warp,
                "head",
                (sign * 0.082, -1.178, 1.805),
                (0.026, 0.026, 0.026),
                k=0.004,
                bones=("head",),
                tags={"eye": sign},
            ),
        ]
    return head


def _mouth(warp):
    cuts = [
        _cone(
            warp,
            "head",
            MOUTH[0],
            MOUTH[1],
            MOUTH_HALF_GAP,
            MOUTH_HALF_GAP,
            aspect=(1.0, 12.0),
            k=0.004,
            subtract=True,
            tags={"mouth": True},
        ),
    ]
    # Retracted semi-aquatic nostrils set midway back along the narrow rostrum!
    for sign in (1, -1):
        cuts.append(
            _blob(
                warp,
                "head",
                (sign * 0.036, -1.445, 1.748),
                (0.011, 0.026, 0.010),
                k=0.005,
                subtract=True,
            )
        )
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
        cone(
            at("hip_joint", -0.02, 0.02, 0.04),
            at("knee", 0.0, 0.01, 0.02),
            0.215,
            0.106,
            (thigh,),
            aspect=(1.0, 0.80),
            k=0.065,
            root=True,
            tags=MUSCLE,
        ),
        blob(
            at("hip_joint", 0.036, -0.08, -0.12),
            (0.082, 0.225, 0.125),
            (thigh,),
            axis=(sign * femur[0], femur[1], femur[2]),
            k=0.055,
            tags=MUSCLE,
        ),
        cone(
            at("hip_joint", -0.075, 0.46, 0.06),
            at("hip_joint", 0.010, -0.02, -0.11),
            0.105,
            0.080,
            ("tail_01", "pelvis", thigh),
            k=0.065,
            root=True,
            tags=MUSCLE,
        ),
        blob(at("knee"), (0.084, 0.084, 0.084), (thigh, shin), k=0.032),
        cone(at("knee"), at("ankle"), 0.092, 0.052, (shin,), aspect=(1.0, 0.86), k=0.032),
        blob(
            at("knee", -0.002, 0.165, -0.145),
            (0.066, 0.155, 0.078),
            (shin,),
            axis=(sign * tibia[0], tibia[1], tibia[2]),
            k=0.040,
            tags=MUSCLE,
        ),
        blob(at("ankle"), (0.058, 0.058, 0.058), (shin, foot), k=0.024),
        cone(at("ankle"), at("ball"), 0.055, 0.050, (foot,), aspect=(0.92, 1.16), k=0.024),
        blob(at("ball", 0.002, -0.014, -0.008), (0.068, 0.072, 0.036), (foot, toe), k=0.020),
        # Three spreading riverbank toes
        cone(
            at("ball", 0.0, -0.018, -0.009),
            at("ball", 0.003, -0.145, -0.016),
            0.036,
            0.027,
            (toe,),
            aspect=(0.80, 1.0),
            k=0.013,
        ),
        cone(
            at("ball", 0.003, -0.145, -0.016),
            at("toe_tip", 0.0, 0.020, -0.003),
            0.027,
            0.020,
            (toe,),
            aspect=(0.80, 1.0),
            k=0.011,
            tags={"claw": "toe3"},
        ),
        cone(
            at("ball", 0.022, -0.008, -0.009),
            at("ball", 0.084, -0.205, -0.022),
            0.032,
            0.019,
            (toe,),
            aspect=(0.80, 1.0),
            k=0.013,
            tags={"claw": "toe4"},
        ),
        cone(
            at("ball", -0.022, -0.008, -0.009),
            at("ball", -0.076, -0.195, -0.020),
            0.032,
            0.019,
            (toe,),
            aspect=(0.80, 1.0),
            k=0.013,
            tags={"claw": "toe2"},
        ),
        cone(
            at("ankle", -0.024, -0.062, -0.155),
            at("ankle", -0.044, -0.095, -0.188),
            0.016,
            0.010,
            (foot,),
            k=0.009,
            tags={"claw": "hallux"},
        ),
    ]


def _arm(warp, sign, side):
    """Powerful muscular spinosaurid fishing forelimbs with three splayed claw-bearing fingers."""
    joint = {name: (sign * x, y, z) for name, (x, y, z) in ARM.items()}

    def at(name, dx=0.0, dy=0.0, dz=0.0):
        x, y, z = joint[name]
        return (x + sign * dx, y + dy, z + dz)

    group = f"arm_{side}"
    arm, forearm, hand = (f"{name}_{side}" for name in ("arm", "forearm", "hand"))

    def cone(a, b, r1, r2, bones, **options):
        return _cone(warp, "body", a, b, r1, r2, bones=bones, group=group, **options)

    def blob(center, radii, bones, **options):
        return _blob(warp, "body", center, radii, bones=bones, group=group, **options)

    return [
        # Muscular shoulder deltoid
        blob(at("glenoid", 0.012, 0.0, 0.02), (0.074, 0.092, 0.086), (arm, "spine_02"), k=0.042, root=True,
             tags=MUSCLE),
        # Thick upper arm (humerus)
        cone(at("glenoid"), at("elbow"), 0.072, 0.052, (arm,), aspect=(1.05, 0.92), k=0.028, root=True, tags=MUSCLE),
        blob(at("elbow"), (0.054, 0.054, 0.054), (arm, forearm), k=0.022),
        # Strong forearm built for gaffing fish & prey
        cone(at("elbow"), at("wrist"), 0.056, 0.038, (forearm,), aspect=(1.05, 0.88), k=0.024, tags=MUSCLE),
        blob(at("wrist"), (0.040, 0.044, 0.036), (forearm, hand), k=0.018),
        # Broad grasping palm
        cone(at("wrist"), at("hand_tip", 0.0, 0.035, 0.022), 0.038, 0.032, (hand,), aspect=(0.82, 1.15), k=0.016),
        # Digit I — massive inner thumb bearing the oversized spinosaurid fishing hook claw!
        cone(
            at("wrist", -0.018, -0.040, -0.024),
            at("hand_tip", -0.038, 0.008, -0.016),
            0.024,
            0.020,
            (hand,),
            k=0.010,
            tags={"claw": "thumb"},
        ),
        # Digit II — long middle slashing finger
        cone(
            at("wrist", -0.004, -0.055, -0.030),
            at("hand_tip", -0.004, -0.020, -0.012),
            0.020,
            0.016,
            (hand,),
            k=0.010,
            tags={"claw": "finger2"},
        ),
        # Digit III — outer grasping finger
        cone(
            at("wrist", 0.018, -0.048, -0.028),
            at("hand_tip", 0.030, 0.002, -0.014),
            0.018,
            0.014,
            (hand,),
            k=0.010,
            tags={"claw": "finger3"},
        ),
    ]


def primitives(anatomy, definition=CANONICAL_DEFINITION):
    """Union Irritator masses first, then mouth and nostril cuts."""
    warp = Warp(anatomy)
    prims = _tail(warp) + _torso_and_sail(warp) + _neck(warp) + _head(warp)
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _leg(warp, sign, side) + _arm(warp, sign, side)
    prims = [_muscle(prim, definition) for prim in prims]
    return prims + _mouth(warp)
