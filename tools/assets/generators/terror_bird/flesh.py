"""Anatomical masses of Phorusrhacos / Kelenken as signed-distance primitives.

Signature Terror Bird silhouette features:
- Huge laterally compressed, deep eagle-like killing skull & curved hooked beak
- Prominent swept-back bristled crown feather crest (reads sharply from above!)
- Sinuous upright muscular S-curved bird neck with hackle ruff at the base
- Compact rounded feathered avian torso with broad layered tail plume fan
- Short feathered vestigial wings tucked neatly against the upper flanks
- Long slender cursorial bird legs (feathered drumstick -> bare scaly tarsus -> 3 talons)
"""

from generators.sculpt.sdf import Prim

from .skeleton import LEG, TAIL, Warp

CANONICAL_DEFINITION = 0.5
# Clean beak gape line separating upper hooked maxilla and shorter tucked lower mandible.
# Stops ahead of the mandible tip and behind the overhanging raptorial hook.
MOUTH = ((0.0, -0.585, 1.724), (0.0, -0.915, 1.718))
HOOK_SPLIT_Y = -0.902
MOUTH_HALF_GAP = 0.0075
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
        grow = 1.0 + 0.14 * (definition - CANONICAL_DEFINITION)
        prim.r1 *= grow
        prim.r2 *= grow
        prim.radii = tuple(value * grow for value in prim.radii)
        prim.k *= 1.0 - 0.5 * (definition - CANONICAL_DEFINITION)
    return prim


def _torso_and_tail(warp):
    # Compact, rounded avian body with deep keeled breast and broad feathered tail fan!
    prims = [
        # Deep avian keel / breast
        _blob(
            warp,
            "body",
            (0.0, -0.22, 1.15),
            (0.205, 0.30, 0.255),
            axis=(0, -1, 0.10),
            k=0.075,
            bones=("spine_01", "spine_02"),
        ),
        # Rounded plumed back & rump
        _blob(
            warp,
            "body",
            (0.0, 0.10, 1.13),
            (0.195, 0.27, 0.225),
            k=0.075,
            bones=("spine_01", "pelvis"),
        ),
        # Upper chest shoulder collar / hackle feather ruff
        _blob(
            warp,
            "body",
            (0.0, -0.37, 1.25),
            (0.155, 0.16, 0.175),
            k=0.06,
            bones=("spine_02", "neck_01"),
            tags=MUSCLE,
        ),
        # Tail base (pygostyle plumed rump)
        _cone(
            warp,
            "body",
            TAIL[0],
            TAIL[1],
            0.145,
            0.110,
            aspect=(0.85, 1.35),
            k=0.045,
            bones=("pelvis", "tail_01"),
        ),
        # Broad flattened avian tail plume fan (wider in X, sleek in Z!)
        _cone(
            warp,
            "body",
            TAIL[1],
            TAIL[2],
            0.105,
            0.135,
            aspect=(0.38, 1.85),
            k=0.032,
            bones=("tail_01", "tail_02"),
        ),
        _cone(
            warp,
            "body",
            TAIL[2],
            TAIL[3],
            0.130,
            0.095,
            aspect=(0.28, 2.05),
            k=0.025,
            bones=("tail_02", "tail_03"),
        ),
    ]
    # Layered lateral tail fan plumes for a crisp feathered bird silhouette from above!
    for sign in (1, -1):
        prims.append(
            _cone(
                warp,
                "body",
                (sign * 0.055, 0.44, 1.11),
                (sign * 0.165, 0.84, 1.00),
                0.046,
                0.024,
                aspect=(0.45, 1.65),
                k=0.024,
                bones=("tail_02", "tail_03"),
            )
        )
    return prims


def _neck(warp):
    # Sinuous, erect muscular bird neck (S-curve silhouette) + bristled nape hackles!
    return [
        _cone(
            warp,
            "neck",
            (0.0, -0.36, 1.24),
            (0.0, -0.45, 1.54),
            0.128,
            0.088,
            aspect=(1.05, 0.94),
            k=0.048,
            bones=("neck_01",),
        ),
        _cone(
            warp,
            "neck",
            (0.0, -0.45, 1.54),
            (0.0, -0.49, 1.80),
            0.088,
            0.076,
            aspect=(1.05, 0.92),
            k=0.030,
            bones=("neck_02",),
        ),
        # Swept nape hackle feather mane along back of neck
        _cone(
            warp,
            "neck",
            (0.0, -0.29, 1.38),
            (0.0, -0.41, 1.82),
            0.064,
            0.042,
            aspect=(0.70, 1.35),
            k=0.036,
            bones=("neck_01", "neck_02"),
            tags=MUSCLE,
        ),
        # Slender avian throat pouch
        _cone(
            warp,
            "neck",
            (0.0, -0.45, 1.22),
            (0.0, -0.53, 1.66),
            0.085,
            0.056,
            aspect=(1.0, 0.85),
            k=0.042,
            bones=("neck_01", "neck_02"),
        ),
    ]


def _head(warp):
    c = warp.crest
    head = [
        # Compact high-crowned raptorial cranium
        _blob(warp, "head", (0.0, -0.55, 1.82), (0.086, 0.120, 0.098), k=0.032, bones=("head",)),
        # HUGE DEEP LATERALLY-COMPRESSED CLEAVER UPPER BEAK!
        _cone(
            warp,
            "head",
            (0.0, -0.60, 1.805),
            (0.0, -0.92, 1.770),
            0.095,
            0.060,
            aspect=(1.75, 0.56),
            k=0.028,
            bones=("head",),
        ),
        # High arched raptor culmen (beak bridge)
        _cone(
            warp,
            "head",
            (0.0, -0.63, 1.885),
            (0.0, -0.945, 1.790),
            0.052,
            0.030,
            aspect=(1.65, 0.55),
            k=0.025,
            bones=("head",),
        ),
        # Fierce downward-curved raptorial hook tip!
        _cone(
            warp,
            "head",
            (0.0, -0.935, 1.775),
            (0.0, -0.998, 1.692),
            0.032,
            0.011,
            aspect=(1.35, 0.62),
            k=0.010,
            bones=("head",),
        ),
        # Sleek lower mandible tucked neatly behind the overhanging upper beak hook
        _cone(
            warp,
            "head",
            (0.0, -0.57, 1.692),
            (0.0, -0.855, 1.695),
            0.048,
            0.020,
            aspect=(1.15, 0.72),
            k=0.010,
            bones=("jaw",),
            group="jaw",
        ),
        # Jaw-to-throat transition
        _cone(
            warp,
            "head",
            (0.0, -0.55, 1.69),
            (0.0, -0.45, 1.58),
            0.044,
            0.062,
            k=0.04,
            bones=("jaw", "neck_02"),
            group="jaw",
        ),
        # ICONIC ERECTILE SWEPT-BACK CROWN FEATHER CREST (3 fanned plumes!)
        _cone(
            warp,
            "head",
            (0.0, -0.54, 1.90),
            (0.0, -0.32 - 0.06 * (c - 1.0), 1.99 + 0.08 * (c - 1.0)),
            0.046 * c,
            0.014,
            aspect=(0.55, 1.55),
            k=0.020,
            bones=("head",),
            tags={"crest": True},
        ),
        _cone(
            warp,
            "head",
            (0.0, -0.49, 1.87),
            (0.0, -0.26 - 0.05 * (c - 1.0), 1.93 + 0.06 * (c - 1.0)),
            0.040 * c,
            0.012,
            aspect=(0.55, 1.45),
            k=0.020,
            bones=("head",),
            tags={"crest": True},
        ),
    ]
    for sign in (1, -1):
        head += [
            # Fierce overhanging eagle brow ridge
            _blob(
                warp,
                "head",
                (sign * 0.054, -0.615, 1.875),
                (0.032, 0.064, 0.022),
                axis=(0, -1, -0.18),
                k=0.020,
                bones=("head",),
            ),
            # Lateral crown crest feathers fanning out slightly for top-down silhouette!
            _cone(
                warp,
                "head",
                (sign * 0.032, -0.52, 1.885),
                (sign * 0.085 * c, -0.34, 1.96 + 0.05 * (c - 1.0)),
                0.028 * c,
                0.010,
                aspect=(0.65, 1.4),
                k=0.018,
                bones=("head",),
                tags={"crest": True},
            ),
            # Piercing forward-set raptor eyeball
            _blob(
                warp,
                "head",
                (sign * 0.060, -0.625, 1.832),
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
            aspect=(1.0, 10.0),
            k=0.0035,
            subtract=True,
            tags={"mouth": True},
        ),
        # Clean vertical clearance cut behind the overhanging raptorial hook so the
        # shorter lower mandible never bridges to the upper beak tip in OpenVDB.
        _cone(
            warp,
            "head",
            (0.0, -0.902, 1.724),
            (0.0, -0.912, 1.635),
            0.020,
            0.024,
            aspect=(1.0, 6.0),
            k=0.004,
            subtract=True,
            tags={"mouth": True},
        ),
    ]
    # Prominent slit avian nostrils on the high upper beak cere.
    for sign in (1, -1):
        cuts.append(
            _blob(
                warp,
                "head",
                (sign * 0.044, -0.745, 1.825),
                (0.009, 0.018, 0.008),
                k=0.005,
                subtract=True,
            )
        )
    return cuts


def _wing(warp, sign, side):
    # Short, rounded feathered flightless wings hugging the upper flanks (dramatic flare on Run/Windup!).
    group = f"wing_{side}"
    wing, forewing = f"wing_{side}", f"forewing_{side}"

    def cone(a, b, r1, r2, bones, **options):
        return _cone(warp, "body", (sign * a[0], a[1], a[2]), (sign * b[0], b[1], b[2]), r1, r2,
                     bones=bones, group=group, **options)

    return [
        # Muscular feathered upper wing shoulder
        cone((0.165, -0.32, 1.18), (0.245, -0.12, 1.10), 0.068, 0.054, (wing, "spine_02"),
             aspect=(0.70, 1.35), k=0.036, root=True),
        # Flattened plumed wing blade sweeping back along the flank
        cone((0.245, -0.12, 1.10), (0.240, 0.14, 1.04), 0.056, 0.024, (forewing,),
             aspect=(0.45, 1.80), k=0.024),
        # Secondary wing-tip plume feathers
        cone((0.232, -0.08, 1.04), (0.228, 0.12, 0.96), 0.042, 0.018, (forewing,),
             aspect=(0.45, 1.65), k=0.022),
    ]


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
        # Feathered avian drumstick thigh (muscular & athletic!)
        cone(
            at("hip_joint", -0.015, 0.01, 0.04),
            at("knee", 0.0, 0.01, 0.02),
            0.165,
            0.072,
            (thigh,),
            aspect=(1.0, 0.85),
            k=0.055,
            root=True,
            tags=MUSCLE,
        ),
        blob(
            at("hip_joint", 0.022, -0.05, -0.10),
            (0.058, 0.155, 0.095),
            (thigh,),
            axis=(sign * femur[0], femur[1], femur[2]),
            k=0.045,
            tags=MUSCLE,
        ),
        blob(at("knee"), (0.058, 0.058, 0.058), (thigh, shin), k=0.024),
        # Long slender scaly cursorial avian shin & tarsometatarsus!
        cone(at("knee"), at("ankle"), 0.062, 0.032, (shin,), aspect=(1.0, 0.90), k=0.024),
        blob(
            at("knee", -0.002, 0.09, -0.10),
            (0.042, 0.095, 0.052),
            (shin,),
            axis=(sign * tibia[0], tibia[1], tibia[2]),
            k=0.032,
            tags=MUSCLE,
        ),
        blob(at("ankle"), (0.036, 0.036, 0.036), (shin, foot), k=0.018),
        cone(at("ankle"), at("ball"), 0.032, 0.030, (foot,), aspect=(0.90, 1.12), k=0.018),
        blob(at("ball", 0.0, -0.008, -0.007), (0.042, 0.045, 0.024), (foot, toe), k=0.016),
        # Three sharp forward raptorial running toes + rear spur hallux!
        cone(
            at("ball", 0.0, -0.014, -0.008),
            at("ball", 0.002, -0.115, -0.015),
            0.024,
            0.018,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.010,
        ),
        cone(
            at("ball", 0.002, -0.115, -0.015),
            at("toe_tip", 0.0, 0.018, -0.002),
            0.018,
            0.014,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.009,
            tags={"claw": "toe3"},
        ),
        cone(
            at("ball", 0.016, -0.006, -0.008),
            at("ball", 0.062, -0.155, -0.020),
            0.022,
            0.014,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.010,
            tags={"claw": "toe4"},
        ),
        cone(
            at("ball", -0.016, -0.006, -0.008),
            at("ball", -0.056, -0.145, -0.018),
            0.022,
            0.014,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.010,
            tags={"claw": "toe2"},
        ),
        # Elevated rear hallux claw
        cone(
            at("ball", -0.014, 0.025, 0.018),
            at("ball", -0.022, 0.075, 0.004),
            0.014,
            0.009,
            (foot,),
            k=0.008,
            tags={"claw": "hallux"},
        ),
    ]


def primitives(anatomy, definition=CANONICAL_DEFINITION):
    warp = Warp(anatomy)
    prims = _torso_and_tail(warp) + _neck(warp) + _head(warp)
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _leg(warp, sign, side) + _wing(warp, sign, side)
    prims = [_muscle(prim, definition) for prim in prims]
    return prims + _mouth(warp)
