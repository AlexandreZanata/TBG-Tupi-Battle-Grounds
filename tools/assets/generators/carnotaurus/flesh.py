"""Anatomical masses of Carnotaurus sastrei as signed-distance primitives.

Signature silhouette features built directly into the SDF:
- Deep, short boxy "bulldog" skull with massive squared jaw and chin
- Iconic thick twin supraorbital brow horns sweeping upward and outward
- Thick bull neck with powerful dorsal nape muscles for headbutt ramming
- Deep vertical ribcage with a rider-friendly dorsal seat along `spine_01`
- Sculpted rows of conical dermal osteoderms along the nape, flanks, and tail
- Tiny vestigial arms tucked against the sternum
- Massive cursorial thighs and heavy three-toed abelisaurid feet (no sickle claw)
"""

from generators.sculpt.sdf import Prim

from .skeleton import LEG, TAIL, Warp

CANONICAL_DEFINITION = 0.5
# Clean, tight mouth seam stopping cleanly behind the rounded snout tip
# so zero dark cavity shadow bleeds onto the nose.
MOUTH = ((0.0, -0.96, 1.770), (0.0, -1.355, 1.762))
MOUTH_HALF_GAP = 0.0065
MUSCLE = {"muscle": True}

# Twin supraorbital brow horns (left side; right mirrors X) — sweeping outward,
# upward, and slightly forward like an authentic charging Carnotaurus bull.
HORN_BASE = (0.086, -1.015, 1.965)
HORN_MID = (0.175, -1.068, 2.105)
HORN_TIP = (0.268, -1.115, 2.245)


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
    """Stronger definition: bolder musculature with crisper transitions."""
    if prim.tags.get("muscle"):
        grow = 1.0 + 0.16 * (definition - CANONICAL_DEFINITION)
        prim.r1 *= grow
        prim.r2 *= grow
        prim.radii = tuple(value * grow for value in prim.radii)
        prim.k *= 1.0 - 0.55 * (definition - CANONICAL_DEFINITION)
    return prim


def _tail(warp):
    # Thick, powerful caudofemoralis tail base tapering to a strong muscular tip.
    radii = (0.215, 0.172, 0.132, 0.096, 0.066, 0.042, 0.018)
    prims = [
        _cone(
            warp,
            "tail",
            TAIL[index],
            TAIL[index + 1],
            radii[index],
            radii[index + 1],
            aspect=(1.22, 0.86),
            k=0.008,
            bones=(f"tail_{index + 1:02}",),
        )
        for index in range(6)
    ]
    # Subtle, sleek dorsal armor keel ridge down the upper tail (avoiding isolated wart blobs).
    for index in range(1, 5):
        _, ty, tz = TAIL[index]
        r = radii[index]
        for sign in (1, -1):
            prims.append(
                _blob(
                    warp,
                    "tail",
                    (sign * r * 0.44, ty + 0.08, tz + r * 0.78),
                    (0.015, 0.055, 0.014),
                    k=0.024,
                    bones=(f"tail_{index + 1:02}",),
                )
            )
    return prims


def _torso(warp):
    # Deep vertical chest (tall in Z) with a sleek dorsal saddle waist at spine_01
    # (y ~ +0.16, half-width ~ 0.255 m) so human_base's thighs clear cleanly.
    prims = [
        # Main deep ribcage & chest mass (forward of seat station)
        _blob(
            warp,
            "body",
            (0.0, -0.22, 1.24),
            (0.245, 0.40, 0.370),
            axis=(0, -1, -0.05),
            k=0.08,
            bones=("spine_01", "spine_02"),
        ),
        # Mid-back saddle station: smoothly contoured back & deep belly
        _blob(
            warp,
            "body",
            (0.0, 0.14, 1.22),
            (0.228, 0.32, 0.340),
            k=0.08,
            bones=("spine_01", "pelvis"),
        ),
        # Muscular pelvic girdle
        _blob(
            warp,
            "body",
            (0.0, 0.40, 1.34),
            (0.195, 0.30, 0.220),
            k=0.07,
            bones=("pelvis",),
        ),
        # Broad muscular shoulders / sternum chest wall
        _blob(
            warp,
            "body",
            (0.0, -0.49, 1.28),
            (0.215, 0.23, 0.255),
            k=0.07,
            bones=("spine_02",),
            tags=MUSCLE,
        ),
        # Dorsal spine ridge running cleanly from shoulders to pelvis
        _cone(
            warp,
            "body",
            (0.0, -0.44, 1.54),
            (0.0, 0.54, 1.50),
            0.068,
            0.068,
            aspect=(1.0, 1.35),
            k=0.07,
            bones=("spine_02", "spine_01", "pelvis"),
        ),
        # Massive tail-base caudofemoralis muscle
        _blob(
            warp,
            "body",
            (0.0, 0.68, 1.33),
            (0.178, 0.30, 0.200),
            k=0.07,
            bones=("pelvis", "tail_01"),
            tags=MUSCLE,
        ),
    ]
    return prims


def _neck(warp):
    # Thick bull-like curved neck supporting the heavy horned skull.
    prims = [
        _cone(
            warp,
            "neck",
            (0.0, -0.46, 1.36),
            (0.0, -0.73, 1.66),
            0.225,
            0.158,
            aspect=(1.12, 0.94),
            k=0.06,
            bones=("neck_01",),
        ),
        _cone(
            warp,
            "neck",
            (0.0, -0.73, 1.66),
            (0.0, -0.89, 1.88),
            0.158,
            0.135,
            aspect=(1.12, 0.92),
            k=0.03,
            bones=("neck_02",),
        ),
        # Thick epaxial bull-neck dorsal muscle ridge (built for ramming!)
        _cone(
            warp,
            "neck",
            (0.0, -0.40, 1.54),
            (0.0, -0.86, 1.96),
            0.140,
            0.095,
            aspect=(1.0, 0.95),
            k=0.055,
            bones=("neck_01", "neck_02"),
            tags=MUSCLE,
        ),
        # Muscular throat / dewlap sweep
        _cone(
            warp,
            "neck",
            (0.0, -0.50, 1.20),
            (0.0, -0.84, 1.64),
            0.148,
            0.096,
            aspect=(1.0, 0.88),
            k=0.055,
            bones=("neck_01", "neck_02"),
        ),
    ]
    # Subtle elongated nape armor ridge keels leading up to the horned crown.
    for sign in (1, -1):
        for ny, nz, bone in ((-0.54, 1.65, "neck_01"), (-0.68, 1.81, "neck_02"), (-0.80, 1.94, "neck_02")):
            prims.append(
                _blob(
                    warp,
                    "neck",
                    (sign * 0.072, ny, nz),
                    (0.016, 0.048, 0.015),
                    k=0.022,
                    bones=(bone,),
                )
            )
    return prims


def _head(warp):
    # Deep, short, blunt boxy Carnotaurus bulldog skull + iconic twin horns!
    head = [
        # Broad heavy cranium
        _blob(warp, "head", (0.0, -0.96, 1.91), (0.142, 0.165, 0.148), k=0.04, bones=("head",)),
        # Tall blunt boxy upper snout (short & vertical like real Carnotaurus!)
        _cone(
            warp,
            "head",
            (0.0, -1.00, 1.885),
            (0.0, -1.295, 1.845),
            0.125,
            0.084,
            aspect=(1.32, 0.78),
            k=0.042,
            bones=("head",),
        ),
        # Blunt rounded bulldog nose tip
        _blob(warp, "head", (0.0, -1.305, 1.835), (0.072, 0.068, 0.086), k=0.03, bones=("head",)),
        # High rugged nasal bridge crest
        _cone(
            warp,
            "head",
            (0.0, -1.02, 1.985),
            (0.0, -1.275, 1.915),
            0.058,
            0.046,
            aspect=(1.1, 1.35),
            k=0.035,
            bones=("head",),
        ),
        # Massive squared lower jaw & deep angular chin
        _cone(
            warp,
            "head",
            (0.0, -0.94, 1.715),
            (0.0, -1.29, 1.720),
            0.086,
            0.048,
            aspect=(1.08, 0.88),
            k=0.016,
            bones=("jaw",),
            group="jaw",
        ),
        _blob(
            warp,
            "head",
            (0.0, -1.27, 1.705),
            (0.052, 0.056, 0.044),
            k=0.018,
            bones=("jaw",),
            group="jaw",
        ),
        # Throat/jaw hinge transition
        _cone(
            warp,
            "head",
            (0.0, -0.93, 1.70),
            (0.0, -0.77, 1.59),
            0.070,
            0.100,
            k=0.05,
            bones=("jaw", "neck_02"),
            group="jaw",
        ),
    ]
    for sign in (1, -1):
        hx0, hy0, hz0 = (sign * HORN_BASE[0], HORN_BASE[1], HORN_BASE[2])
        # Short bony horn pedicle base that nests seamlessly inside the swept keratin bull horn.
        hx1 = sign * (HORN_BASE[0] + (HORN_MID[0] - HORN_BASE[0]) * 0.55)
        hy1 = HORN_BASE[1] + (HORN_MID[1] - HORN_BASE[1]) * 0.55
        hz1 = HORN_BASE[2] + (HORN_MID[2] - HORN_BASE[2]) * 0.55
        head += [
            # Massive jaw adductor / cheek muscle
            _blob(
                warp,
                "head",
                (sign * 0.095, -0.93, 1.86),
                (0.068, 0.098, 0.092),
                k=0.032,
                bones=("head",),
                tags=MUSCLE,
            ),
            # Heavy overhanging supraorbital brow boss
            _blob(
                warp,
                "head",
                (sign * 0.082, -1.03, 1.975),
                (0.052, 0.082, 0.038),
                axis=(0, -1, -0.18),
                k=0.025,
                bones=("head",),
            ),
            # Bony horn pedicle core (smoothly nested inside the swept keratin sheath -> zero step!)
            _cone(
                warp,
                "head",
                (hx0, hy0, hz0),
                (hx1, hy1, hz1),
                0.054,
                0.026,
                aspect=(1.0, 1.18),
                k=0.022,
                bones=("head",),
                tags={"horn": sign},
            ),
            # Forward-angled predatory eyeball tucked under the heavy brow ridge
            _blob(
                warp,
                "head",
                (sign * 0.094, -1.052, 1.915),
                (0.031, 0.031, 0.031),
                k=0.005,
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
    # Prominent paired Carnotaurus nostrils near the tall blunt snout front.
    for sign in (1, -1):
        cuts.append(
            _blob(
                warp,
                "head",
                (sign * 0.048, -1.305, 1.872),
                (0.013, 0.020, 0.012),
                k=0.006,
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
        # Huge muscular cursorial thigh
        cone(
            at("hip_joint", -0.02, 0.02, 0.05),
            at("knee", 0.0, 0.01, 0.02),
            0.248,
            0.122,
            (thigh,),
            aspect=(1.0, 0.80),
            k=0.07,
            root=True,
            tags=MUSCLE,
        ),
        blob(
            at("hip_joint", 0.042, -0.09, -0.14),
            (0.092, 0.255, 0.140),
            (thigh,),
            axis=(sign * femur[0], femur[1], femur[2]),
            k=0.06,
            tags=MUSCLE,
        ),
        # Thick hamstring connecting tail base to femur
        cone(
            at("hip_joint", -0.085, 0.52, 0.07),
            at("hip_joint", 0.010, -0.03, -0.13),
            0.120,
            0.092,
            ("tail_01", "pelvis", thigh),
            k=0.07,
            root=True,
            tags=MUSCLE,
        ),
        blob(at("knee"), (0.095, 0.095, 0.095), (thigh, shin), k=0.035),
        cone(at("knee"), at("ankle"), 0.104, 0.060, (shin,), aspect=(1.0, 0.86), k=0.035),
        blob(
            at("knee", -0.002, 0.185, -0.155),
            (0.074, 0.175, 0.088),
            (shin,),
            axis=(sign * tibia[0], tibia[1], tibia[2]),
            k=0.045,
            tags=MUSCLE,
        ),
        blob(at("ankle"), (0.066, 0.066, 0.066), (shin, foot), k=0.028),
        cone(at("ankle"), at("ball"), 0.062, 0.056, (foot,), aspect=(0.92, 1.18), k=0.028),
        blob(at("ball", 0.002, -0.012, -0.009), (0.072, 0.075, 0.040), (foot, toe), k=0.022),
        # Three heavy weight-bearing abelisaurid toes (all grounded, NO raptor sickle claw!)
        # Center toe (digit III - longest and thickest)
        cone(
            at("ball", 0.0, -0.018, -0.010),
            at("ball", 0.003, -0.145, -0.018),
            0.040,
            0.031,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.014,
        ),
        cone(
            at("ball", 0.003, -0.145, -0.018),
            at("toe_tip", 0.0, 0.022, -0.003),
            0.031,
            0.024,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.012,
            tags={"claw": "toe3"},
        ),
        # Outer toe (digit IV)
        cone(
            at("ball", 0.024, -0.008, -0.010),
            at("ball", 0.084, -0.205, -0.024),
            0.036,
            0.022,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.014,
            tags={"claw": "toe4"},
        ),
        # Inner toe (digit II - sturdy grounded inner toe)
        cone(
            at("ball", -0.024, -0.008, -0.010),
            at("ball", -0.074, -0.195, -0.022),
            0.036,
            0.022,
            (toe,),
            aspect=(0.82, 1.0),
            k=0.014,
            tags={"claw": "toe2"},
        ),
        # Tiny rear dewclaw / hallux
        cone(
            at("ankle", -0.028, -0.070, -0.175),
            at("ankle", -0.048, -0.105, -0.210),
            0.018,
            0.011,
            (foot,),
            k=0.010,
            tags={"claw": "hallux"},
        ),
    ]


def _arm(warp, sign, side):
    # Authentic stubby vestigial Carnotaurus forelimbs tucked cleanly against the deep chest.
    def at(x, y, z):
        return (sign * x, y, z)

    group = f"arm_{side}"
    arm, forearm, hand = (f"{name}_{side}" for name in ("arm", "forearm", "hand"))

    def cone(a, b, r1, r2, bones, **options):
        return _cone(warp, "body", at(*a), at(*b), r1, r2, bones=bones, group=group, **options)

    def blob(center, radii, bones, **options):
        return _blob(warp, "body", at(*center), radii, bones=bones, group=group, **options)

    return [
        blob((0.172, -0.505, 1.185), (0.048, 0.062, 0.058), (arm, "spine_02"), k=0.035, root=True),
        cone((0.165, -0.51, 1.18), (0.198, -0.43, 1.07), 0.042, 0.026, (arm,), aspect=(1.0, 0.9), k=0.02, root=True),
        cone((0.198, -0.43, 1.07), (0.194, -0.48, 1.01), 0.026, 0.022, (forearm,), aspect=(1.0, 0.9), k=0.016),
        blob((0.188, -0.495, 0.978), (0.020, 0.024, 0.026), (hand,), k=0.012),
    ]


def primitives(anatomy, definition=CANONICAL_DEFINITION):
    """Union Carnotaurus masses first, then mouth and nostril cuts."""
    warp = Warp(anatomy)
    prims = _tail(warp) + _torso(warp) + _neck(warp) + _head(warp)
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _leg(warp, sign, side) + _arm(warp, sign, side)
    prims = [_muscle(prim, definition) for prim in prims]
    return prims + _mouth(warp)
