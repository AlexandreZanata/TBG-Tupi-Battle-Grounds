"""Megatherium americanum masses as signed-distance primitives.

Signature Brazilian giant ground sloth anatomy:
- Enormous pear-shaped broad hindquarters and deep barrel belly
- Towering shaggy shoulder hump / gorilla-like pectoral mantle
- Massive conical muscular tripod tail sweeping back and down
- Long heavily muscled forearms built for tearing down branches and colossal AoE slams
- Blunt stout bear/sloth muzzle with rounded cheeks, dark brow ridge and small round ears
"""

from generators.sculpt.sdf import Prim

from .skeleton import EAR, FORE, HIND

MOUTH = ((0.0, -0.725, 0.618), (0.0, -0.895, 0.612))
MOUTH_HALF_GAP = 0.0082
MOUTH_WIDTH = 9.5


def _cone(a, b, r1, r2, bones, **options):
    return Prim("cone", tuple(a), tuple(b), r1, r2, bones=bones, **options)


def _blob(center, radii, bones, **options):
    return Prim("ellipsoid", tuple(center), radii=tuple(radii), bones=bones, **options)


def _trunk():
    return [
        # Deep pear-shaped giant sloth barrel belly (widest toward the massive hips!)
        _blob((0, 0.08, 0.56), (0.310, 0.440, 0.285), ("spine_01", "spine_02"), axis=(0, -1, 0.14), k=0.11),
        # Colossal broad muscular pelvis & rump built to anchor upright rearing
        _blob((0, 0.34, 0.51), (0.315, 0.265, 0.255), ("pelvis",), k=0.10),
        _blob((0, 0.47, 0.46), (0.245, 0.140, 0.205), ("pelvis", "tail_01"), k=0.09),
        # Tall hulking gorilla-like chest & shoulder mantle
        _blob((0, -0.24, 0.64), (0.265, 0.245, 0.255), ("spine_02",), k=0.095),
        # Shaggy dorsal shoulder hump / mane crest rising cleanly behind the neck!
        _blob((0, -0.20, 0.83), (0.185, 0.220, 0.125), ("spine_02",), axis=(0, -1, 0.08), k=0.085),
        # Hanging heavy shaggy belly contour
        _blob((0, 0.05, 0.37), (0.270, 0.360, 0.145), ("spine_01",), k=0.10),
        # Broad shaggy spine ridge uniting shoulder hump and massive rump
        _cone((0, -0.26, 0.86), (0, 0.42, 0.72), 0.110, 0.095, ("spine_02", "spine_01", "pelvis"),
              aspect=(1.0, 1.85), k=0.095),
    ]


def _head():
    head = [
        # Distinct muscular ground-sloth neck separating skull clearly from shoulder hump!
        _cone((0, -0.36, 0.70), (0, -0.60, 0.71), 0.175, 0.125, ("neck",), aspect=(1.02, 0.96), k=0.065),
        # Distinct rounded giant-sloth cranium
        _blob((0, -0.655, 0.725), (0.118, 0.135, 0.118), ("head",), k=0.042),
        # Stout cylindrical sloth/bear muzzle protruding clearly ahead of the brow
        _cone((0, -0.685, 0.682), (0, -0.845, 0.648), 0.102, 0.078, ("head",), aspect=(1.04, 0.98), k=0.038),
        # Rounded fleshy nose pad & upper lip
        _blob((0, -0.868, 0.654), (0.082, 0.048, 0.060), ("head",), k=0.030),
        # Deep sturdy lower jaw
        _cone((0, -0.660, 0.606), (0, -0.845, 0.584), 0.082, 0.060, ("jaw",), aspect=(1.00, 0.94), k=0.020,
              group="jaw"),
        _cone((0, -0.660, 0.606), (0, -0.490, 0.605), 0.085, 0.120, ("jaw", "neck"), k=0.045, group="jaw"),
    ]
    for sign in (1, -1):
        head += [
            # Heavy furred cheeks / jowls below the eye socket
            _blob((sign * 0.088, -0.695, 0.658), (0.046, 0.088, 0.062), ("head",), k=0.032),
            # Defined furry brow ridge framing proud, clearly visible eyes!
            _blob((sign * 0.088, -0.715, 0.768), (0.042, 0.056, 0.024), ("head",), axis=(0, -1, -0.18), k=0.022),
            # Expressive eyes seated proud of the cheek flank so they read clearly from every angle!
            _blob((sign * 0.118, -0.728, 0.732), (0.0225, 0.0225, 0.0225), ("head",), k=0.004,
                  tags={"eye": sign}),
            # Prominent round bear/sloth ears standing cleanly proud of the cranium!
            _blob((sign * EAR[0][0], EAR[0][1] - 0.004, EAR[0][2] + 0.020), (0.026, 0.034, 0.038),
                  (f"ear_{'l' if sign > 0 else 'r'}",), axis=(0, -1, 0.0), k=0.016, tags={"ear": sign}),
        ]
    return head


def _tripod_tail():
    """Thick, heavy, conical muscular Megatherium tripod tail built to brace bipedal stances."""
    return [
        _cone((0, 0.44, 0.46), (0, 0.67, 0.31), 0.175, 0.125, ("tail_01",), aspect=(1.05, 1.05), k=0.07),
        _cone((0, 0.67, 0.31), (0, 0.85, 0.19), 0.125, 0.082, ("tail_02",), aspect=(1.02, 1.02), k=0.05),
        _cone((0, 0.85, 0.19), (0, 1.00, 0.11), 0.082, 0.042, ("tail_03",), aspect=(1.0, 1.0), k=0.03),
    ]


def _cuts():
    cuts = [
        Prim("plane", (0.0, -0.896, 0.0), axis=(0.0, -1.0, 0.0), k=0.050, subtract=True),
        _cone((0.0, -0.755, 0.616), (0.0, -0.905, 0.608), MOUTH_HALF_GAP, MOUTH_HALF_GAP, (),
              aspect=(1.0, MOUTH_WIDTH), k=0.011, subtract=True, tags={"mouth": True}),
    ]
    for sign in (1, -1):
        cuts.append(_blob((sign * 0.038, -0.888, 0.668), (0.015, 0.013, 0.010), (),
                          axis=(sign * 0.3, -1, 0.25), k=0.009, subtract=True))
    return cuts


def _limb(limb, sign, side):
    joints = {name: (sign * x, y, z) for name, (x, y, z) in (HIND if limb == "hind" else FORE).items()}
    group = f"{limb}_{side}"
    names = ("thigh", "shin", "foot", "toe") if limb == "hind" else ("upperarm", "forearm", "hand", "finger")
    upper, lower, foot, toe = (f"{name}_{side}" for name in names)

    def at(name, dx=0.0, dy=0.0, dz=0.0):
        x, y, z = joints[name]
        return (x + sign * dx, y + dy, z + dz)

    if limb == "hind":
        root = _blob(at("hip_joint", 0.025, -0.020, -0.050), (0.165, 0.220, 0.215), (upper, "pelvis"), k=0.09,
                     group=group, root=True)
        w_up, w_low = 0.132, 0.105
    else:
        # Hulking, heavily muscled gorilla/sloth shoulders and huge shaggy forearms!
        root = _blob(at("hip_joint", 0.022, 0.005, 0.015), (0.155, 0.180, 0.205), (upper, "spine_02"), k=0.09,
                     group=group, root=True)
        w_up, w_low = 0.128, 0.108

    prims = [
        root,
        _cone(at("hip_joint"), at("knee"), w_up, w_low * 1.04, (upper,), aspect=(1.0, 0.96), k=0.06, group=group),
        _blob(at("knee"), (w_low, w_low, w_low), (upper, lower), k=0.05, group=group),
        _cone(at("knee"), at("ankle"), w_low * 1.04, w_low * 0.80, (lower,), aspect=(1.0, 0.94), k=0.05,
              group=group),
        _blob(at("ankle"), (w_low * 0.76, w_low * 0.82, w_low * 0.74), (lower, foot), k=0.035, group=group),
        _cone(at("ankle"), at("ball"), w_low * 0.78, w_low * 0.72, (foot,), aspect=(0.95, 1.08), k=0.035,
              group=group),
        # Broad heavy furry paw pad anchoring the colossal curved claws
        _blob(at("ball", -0.005, -0.045, -0.010), (0.072, 0.088, 0.032), (foot, toe), k=0.022, group=group),
    ]
    return prims


def primitives():
    """Union all Megatherium masses first, then clean mouth and nostril cuts."""
    prims = _trunk() + _head() + _tripod_tail()
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _limb("hind", sign, side) + _limb("fore", sign, side)
    return prims + _cuts()
