"""Anatomical masses of the Ankylosaurus Tank Mount as signed-distance primitives.

Authored at half size (scale ~2.0 -> 3.70 m final length):
- Broad, heavy domed armored carapace with a contoured central saddle waist (`y ~ -0.02`)
  so the Tupi war saddle nests snugly between the armored shoulders and wide pelvic shield
  with zero rider-leg clipping
- Thick cervical nuchal half-rings protecting the muscular neck
- Broad armored triangular skull with overhanging brow ridges and sturdy herbivore beak
- Four pillar-like armored reptilian legs on broad four-toed feet
- Heavy armored tail tapering toward a massive twin-lobed bony Tail Club (`tail_03`)
"""

from generators.sculpt.sdf import Prim

from .skeleton import LIMBS

# Clean tight mouth seam separating upper horned skull/beak from sturdy lower jaw.
MOUTH = ((0.0, -0.56, 0.340), (0.0, -0.785, 0.326))
MOUTH_HALF_GAP = 0.0045


def _cone(a, b, r1, r2, **options):
    return Prim("cone", a, b, r1, r2, **options)


def _blob(center, radii, **options):
    return Prim("ellipsoid", center, radii=radii, **options)


def _torso_and_carapace():
    """Broad living-fortress body with contoured saddle waist and wide armored fore/aft shields."""
    prims = [
        # Saddle cradle waist (`y = -0.02`, half-width 0.135 -> 0.27 m final, top z = 0.625 -> 1.25 m!).
        # Clean, smooth elliptical cross-section so `ankylosaurus_saddle` hugs zero-gap & zero-clip!
        _blob((0.0, -0.02, 0.475), (0.136, 0.19, 0.150), k=0.045, bones=("spine_01",)),
        # Broad armored pectoral / shoulder shield IN FRONT of rider knees (`y = -0.26`)!
        _blob((0.0, -0.26, 0.455), (0.205, 0.175, 0.160), k=0.050, bones=("spine_02",)),
        # Massive armored dorsal shoulder dome (smooth continuous protective wall ahead of saddle)
        _blob((0.0, -0.27, 0.545), (0.178, 0.145, 0.095), k=0.052, bones=("spine_02",)),
        # Broad turtle-like armored pelvic / hip shield BEHIND rider legs (`y = +0.25`)!
        _blob((0.0, 0.24, 0.460), (0.220, 0.210, 0.165), k=0.052, bones=("pelvis", "spine_01")),
        # Raised domed armored rump carapace (smooth arched shell behind the saddle)
        _blob((0.0, 0.27, 0.555), (0.192, 0.185, 0.102), k=0.052, bones=("pelvis",)),
        # Solid armored underbelly keel uniting chest, saddle belly and pelvis cleanly
        _cone((0.0, -0.32, 0.370), (0.0, 0.30, 0.375), 0.145, 0.155, aspect=(0.72, 1.15), k=0.045,
              bones=("spine_02", "spine_01", "pelvis")),
        # Thick armored pectoral brisket chest
        _blob((0.0, -0.40, 0.405), (0.155, 0.120, 0.120), k=0.040, bones=("spine_02", "neck")),
    ]
    # Smoothly blended lateral carapace armor rims fore and aft of the saddle stirrup channel!
    for sign in (1, -1):
        prims += [
            _cone((sign * 0.165, -0.37, 0.470), (sign * 0.175, -0.17, 0.485), 0.056, 0.048,
                  aspect=(0.78, 1.32), k=0.042, bones=("spine_02",)),
            _cone((sign * 0.175, 0.13, 0.485), (sign * 0.195, 0.37, 0.468), 0.052, 0.060,
                  aspect=(0.78, 1.32), k=0.042, bones=("pelvis",)),
        ]
    return prims


def _neck_and_head():
    """Heavy armored cervical half-rings and triangular horned ankylosaur skull."""
    prims = [
        # Muscular short thick neck
        _cone((0.0, -0.35, 0.435), (0.0, -0.52, 0.415), 0.130, 0.102, aspect=(0.95, 1.10), k=0.038,
              bones=("neck", "spine_02")),
        # Iconic twin armored cervical half-rings (bony neck collar bands!)
        _blob((0.0, -0.40, 0.525), (0.140, 0.048, 0.052), k=0.020, bones=("neck", "spine_02")),
        _blob((0.0, -0.47, 0.495), (0.124, 0.042, 0.045), k=0.018, bones=("neck",)),
        # Broad, armored triangular ankylosaur cranium (flat armoured roof!)
        _blob((0.0, -0.575, 0.415), (0.118, 0.110, 0.082), k=0.028, bones=("head",)),
        # Tapered armored snout tapering to a tough curved herbivore beak!
        _cone((0.0, -0.59, 0.405), (0.0, -0.765, 0.365), 0.102, 0.052, aspect=(0.82, 1.25), k=0.025,
              bones=("head",)),
        # Blunt rounded keratin beak tip
        _blob((0.0, -0.775, 0.358), (0.048, 0.040, 0.038), k=0.018, bones=("head",)),
        # Thick armored nasal armor cap
        _blob((0.0, -0.665, 0.452), (0.072, 0.075, 0.032), k=0.020, bones=("head",)),
        # Heavy lower jaw
        _cone((0.0, -0.55, 0.320), (0.0, -0.745, 0.308), 0.068, 0.036, aspect=(0.75, 1.20), k=0.014,
              bones=("jaw",), group="jaw"),
        _cone((0.0, -0.54, 0.325), (0.0, -0.45, 0.350), 0.064, 0.080, k=0.032,
              bones=("jaw", "neck"), group="jaw"),
    ]
    for sign in (1, -1):
        prims += [
            # Heavy overhanging bony brow boss (protects eye & anchors upper skull horn)
            _blob((sign * 0.088, -0.605, 0.455), (0.042, 0.058, 0.028), k=0.016, bones=("head",)),
            # Lower cheek boss (anchors lower jugal horn)
            _blob((sign * 0.095, -0.570, 0.365), (0.036, 0.048, 0.028), k=0.016, bones=("head",)),
            # Piercing reptilian eye set visibly beneath the overhanging armored brow!
            _blob((sign * 0.104, -0.635, 0.412), (0.022, 0.022, 0.022), k=0.004, bones=("head",),
                  tags={"eye": sign}),
        ]
    return prims


def _tail_and_club():
    """Armored tail stiffened toward a MASSIVE twin-lobed bony war club (`tail_03`)!"""
    prims = [
        # Muscular armored tail root
        _cone((0.0, 0.34, 0.445), (0.0, 0.66, 0.372), 0.138, 0.080, aspect=(0.95, 1.15), k=0.040,
              bones=("pelvis", "tail_01")),
        # Mid tail handle (sleek armored shaft that swings the club like a war hammer!)
        _cone((0.0, 0.66, 0.372), (0.0, 0.90, 0.340), 0.078, 0.052, aspect=(0.92, 1.08), k=0.028,
              bones=("tail_01", "tail_02")),
        # Club stem
        _cone((0.0, 0.88, 0.340), (0.0, 1.02, 0.340), 0.054, 0.074, aspect=(0.82, 1.25), k=0.022,
              bones=("tail_02", "tail_03")),
        # ICONIC MASSIVE TWIN-LOBED BONY TAIL CLUB (`~0.52 m` wide × `0.48 m` long in final meters!!)
        _blob((0.0, 1.015, 0.342), (0.090, 0.108, 0.078), k=0.028, bones=("tail_03",), tags={"club": True}),
    ]
    for sign in (1, -1):
        # Huge lateral twin bony club lobes (unmistakable mace/hammer silhouette from top-down camera!)
        prims += [
            _blob((sign * 0.070, 1.005, 0.342), (0.070, 0.118, 0.074), axis=(sign * 0.15, 1.0, 0.0),
                  k=0.026, bones=("tail_03",), tags={"club": True}),
            # Rear knob lobe completing the iconic Ankylosaurus war-club tip
            _blob((sign * 0.044, 1.075, 0.340), (0.050, 0.068, 0.058), k=0.024,
                  bones=("tail_03",), tags={"club": True}),
        ]
    return prims


def _mouth():
    cuts = [
        _cone(MOUTH[0], MOUTH[1], MOUTH_HALF_GAP, MOUTH_HALF_GAP, aspect=(1.0, 8.0),
              k=0.003, subtract=True, tags={"mouth": True}),
    ]
    for sign in (1, -1):
        cuts.append(_blob((sign * 0.036, -0.755, 0.382), (0.009, 0.012, 0.008), k=0.004, subtract=True))
    return cuts


def _leg(limb, sign, side):
    joint = {name: (sign * x, y, z) for name, (x, y, z) in LIMBS[limb].items()}

    def at(name, dx=0.0, dy=0.0, dz=0.0):
        x, y, z = joint[name]
        return (x + sign * dx, y + dy, z + dz)

    group = f"{limb}_{side}"
    names = ("thigh", "shin", "foot", "toe") if limb == "hind" else ("upperarm", "forearm", "hand", "finger")
    upper, lower, foot, toe = (f"{n}_{side}" for n in names)
    hip_r = 0.118 if limb == "hind" else 0.110
    knee_r = 0.078 if limb == "hind" else 0.072
    ankle_r = 0.060 if limb == "hind" else 0.056
    return [
        # Muscular upper leg armored pillar
        _cone(at("hip_joint", -0.02, 0.0, 0.04), at("knee"), hip_r, knee_r, aspect=(1.0, 0.92),
              k=0.042, bones=(upper,), group=group, root=True),
        _blob(at("knee"), (knee_r * 0.92, knee_r * 0.95, knee_r * 0.88), k=0.024,
              bones=(upper, lower), group=group),
        # Thick columnar lower leg
        _cone(at("knee"), at("ankle"), knee_r * 0.90, ankle_r, aspect=(1.0, 0.95),
              k=0.026, bones=(lower,), group=group),
        _blob(at("ankle"), (ankle_r * 0.98, ankle_r * 0.98, ankle_r * 0.85), k=0.020,
              bones=(lower, foot), group=group),
        # Broad heavy elephantine armored foot pad
        _cone(at("ankle"), at("ball", 0.0, 0.0, 0.005), ankle_r * 0.95, 0.068, aspect=(0.95, 1.08),
              k=0.018, bones=(foot,), group=group),
        _blob(at("ball", 0.0, -0.015, 0.008), (0.076, 0.082, 0.036), k=0.018,
              bones=(foot, toe), group=group),
        _blob(at("toe_tip", 0.0, 0.010, 0.012), (0.066, 0.048, 0.028), k=0.016,
              bones=(toe,), group=group, tags={"foot": limb}),
    ]


def primitives():
    prims = _torso_and_carapace() + _neck_and_head() + _tail_and_club()
    for sign, side in ((1, "l"), (-1, "r")):
        for limb in ("hind", "fore"):
            prims += _leg(limb, sign, side)
    return prims + _mouth()
