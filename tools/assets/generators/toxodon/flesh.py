"""Toxodon masses as signed-distance primitives (SR13).

Masses carry the joints that move them and a group, so skin weights never
cross from a leg into the barrel except through the leg's root mass. The
mouth sits low across the broad muzzle; its cut and the jaw split derive
from `MOUTH`. Ears are thin discs owned by their own joints. Each foot ends
in three blunt, hoof-like toes on a shared pad.
"""

from generators.sculpt.sdf import Prim

from .skeleton import EAR, FORE, HIND

# Mouth line at the corner and at the front; the lip crease and jaw split derive from it.
MOUTH = ((0.0, -0.650, 0.440), (0.0, -0.875, 0.422))
# Wide enough (>= 1.5x runtime voxel) with a soft smooth-subtraction radius so
# marching cubes forms a clean rounded lip groove instead of a pinched dark slit.
MOUTH_HALF_GAP = 0.0095
MOUTH_WIDTH = 14.5


def _cone(a, b, r1, r2, bones, **options):
    return Prim("cone", tuple(a), tuple(b), r1, r2, bones=bones, **options)


def _blob(center, radii, bones, **options):
    return Prim("ellipsoid", tuple(center), radii=tuple(radii), bones=bones, **options)


def _trunk():
    return [
        _blob((0, 0.08, 0.520), (0.275, 0.460, 0.255), ("spine_01", "spine_02"), axis=(0, -1, 0.03), k=0.10),
        _blob((0, 0.40, 0.530), (0.250, 0.235, 0.225), ("pelvis",), k=0.09),
        _blob((0, 0.56, 0.510), (0.185, 0.110, 0.175), ("pelvis",), k=0.08),
        # A deep chest under high shoulders.
        _blob((0, -0.24, 0.520), (0.255, 0.250, 0.285), ("spine_02",), k=0.09),
        _blob((0, 0.05, 0.380), (0.240, 0.380, 0.150), ("spine_01",), k=0.10),
        # The withers hump, then the dorsal line falling toward the rump.
        _blob((0, -0.20, 0.725), (0.175, 0.230, 0.120), ("spine_02",), k=0.09),
        _cone((0, -0.30, 0.785), (0, 0.50, 0.685), 0.080, 0.052, ("spine_02", "spine_01", "pelvis"),
              aspect=(1.0, 2.4), k=0.09),
    ]


def _head():
    head = [
        _cone((0, -0.30, 0.590), (0, -0.515, 0.565), 0.225, 0.190, ("neck",), aspect=(1.05, 0.95), k=0.08),
        _blob((0, -0.565, 0.585), (0.160, 0.170, 0.150), ("head",), k=0.05),
        # The very broad, deep, blunt muzzle, rounded at the front (see `_cuts`).
        _cone((0, -0.590, 0.520), (0, -0.765, 0.470), 0.150, 0.128, ("head",), aspect=(1.36, 1.05), k=0.05),
        # The fleshy upper lip and nose pad, rounded over the mouth line.
        _blob((0, -0.812, 0.476), (0.158, 0.068, 0.088), ("head",), k=0.04),
        _cone((0, -0.575, 0.430), (0, -0.800, 0.392), 0.110, 0.090, ("jaw",), aspect=(1.20, 0.95), k=0.02,
              group="jaw"),
        _cone((0, -0.575, 0.430), (0, -0.380, 0.430), 0.100, 0.150, ("jaw", "neck"), k=0.05, group="jaw"),
    ]
    for sign in (1, -1):
        head += [
            _blob((sign * 0.120, -0.620, 0.500), (0.060, 0.120, 0.085), ("head",), k=0.04),
            # Heavy brows over small eyes set high on the skull; the eyes stand
            # just proud of the muzzle's flank so they read from the game camera.
            _blob((sign * 0.100, -0.600, 0.650), (0.055, 0.070, 0.030), ("head",), axis=(0, -1, -0.1), k=0.03),
            _blob((sign * 0.156, -0.612, 0.618), (0.0170, 0.0170, 0.0170), ("head",), k=0.004,
                  tags={"eye": sign}),
            _blob((sign * EAR[0][0], EAR[0][1] + 0.004, EAR[0][2] + 0.022), (0.013, 0.032, 0.030),
                  (f"ear_{'l' if sign > 0 else 'r'}",), axis=(0, -1, 0.0), k=0.014, tags={"ear": sign}),
        ]
    return head


def _tail():
    return [
        _cone((0, 0.600, 0.575), (0, 0.665, 0.495), 0.034, 0.024, ("tail_01",), k=0.03),
        _cone((0, 0.665, 0.495), (0, 0.695, 0.392), 0.024, 0.014, ("tail_02",), k=0.015),
        _blob((0, 0.697, 0.372), (0.020, 0.020, 0.034), ("tail_02",), k=0.010, tags={"tuft": True}),
    ]


def _cuts():
    cuts = [
        # Soft-planed broad muzzle tip so the front stays gently rounded.
        Prim("plane", (0.0, -0.872, 0.0), axis=(0.0, -1.0, 0.0), k=0.065, subtract=True),
        # Shallow anatomical lip groove: positioned along the front outer jaw
        # so the upper lip overhangs cleanly without cutting a deep dark tunnel.
        _cone((0.0, -0.710, 0.436), (0.0, -0.888, 0.418), MOUTH_HALF_GAP, MOUTH_HALF_GAP, (),
              aspect=(1.0, MOUTH_WIDTH), k=0.014, subtract=True, tags={"mouth": True}),
    ]
    # Gentle, forward-and-up nostrils: smooth anatomical indents, never sharp pits.
    for sign in (1, -1):
        cuts.append(_blob((sign * 0.064, -0.866, 0.506), (0.020, 0.016, 0.013), (), axis=(sign * 0.35, -1, 0.35),
                          k=0.012, subtract=True))
    return cuts


def _toes(ball, sign, bones, group, spreads, length, radius):
    toes = []
    for spread in spreads:
        tip = (ball[0] + sign * spread, ball[1] - length, ball[2] - 0.008)
        toes.append(_cone((ball[0] + sign * spread * 0.5, ball[1] - 0.006, ball[2] - 0.002), tip, radius,
                          radius * 0.86, bones, k=0.008, group=group, tags={"nail": True}))
    # A broad pad joins the toes under the foot.
    toes.append(_blob((ball[0], ball[1] - length * 0.35, ball[2] - 0.006), (max(spreads) * 1.25, length * 0.7, 0.012),
                      bones, k=0.014, group=group))
    return toes


def _limb(limb, sign, side):
    joints = {name: (sign * x, y, z) for name, (x, y, z) in (HIND if limb == "hind" else FORE).items()}
    group = f"{limb}_{side}"
    names = ("thigh", "shin", "foot", "toe") if limb == "hind" else ("upperarm", "forearm", "hand", "finger")
    upper, lower, foot, toe = (f"{name}_{side}" for name in names)

    def at(name, dx=0.0, dy=0.0, dz=0.0):
        x, y, z = joints[name]
        return (x + sign * dx, y + dy, z + dz)

    if limb == "hind":
        root = _blob(at("hip_joint", 0.020, -0.020, -0.060), (0.150, 0.220, 0.200), (upper, "pelvis"), k=0.08,
                     group=group, root=True)
        width = 0.122
    else:
        root = _blob(at("hip_joint", 0.015, 0.010, 0.010), (0.140, 0.170, 0.190), (upper, "spine_02"), k=0.08,
                     group=group, root=True)
        width = 0.118
    prims = [
        root,
        _blob(at("knee"), (width, width, width), (upper, lower), k=0.05, group=group),
        _cone(at("knee"), at("ankle"), width * 0.98, width * 0.78, (lower,), aspect=(1.0, 0.92), k=0.05,
              group=group),
        _blob(at("ankle"), (width * 0.74, width * 0.80, width * 0.74), (lower, foot), k=0.03, group=group),
        _cone(at("ankle"), at("ball"), width * 0.78, width * 0.74, (foot,), aspect=(0.95, 1.05), k=0.03,
              group=group),
    ]
    prims += _toes(joints["ball"], sign, (toe,), group, (-0.052, 0.0, 0.052), 0.046, 0.032)
    return prims


def primitives():
    """Union masses first, then the mouth and nostril cuts."""
    prims = _trunk() + _head() + _tail()
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _limb("hind", sign, side) + _limb("fore", sign, side)
    return prims + _cuts()
