"""Capybara masses as signed-distance primitives (SR12).

Masses carry the joints that move them and a group, so skin weights never
cross from a leg into the barrel except through the leg's root mass. The
mouth sits low under the deep muzzle; its cut and the jaw split derive from
`MOUTH`. Ears are thin discs owned by their own joints.
"""

from generators.sculpt.sdf import Prim

from .skeleton import EAR, FORE, HIND

# Mouth line at the corner and at the front; the cut and the jaw split derive from it.
MOUTH = ((0.0, -0.600, 0.398), (0.0, -0.785, 0.392))
# Two runtime voxels wide, so decimation keeps the slot clean where it meets the flat face.
MOUTH_HALF_GAP = 0.0060


def _cone(a, b, r1, r2, bones, **options):
    return Prim("cone", tuple(a), tuple(b), r1, r2, bones=bones, **options)


def _blob(center, radii, bones, **options):
    return Prim("ellipsoid", tuple(center), radii=tuple(radii), bones=bones, **options)


def _trunk():
    return [
        _blob((0, 0.02, 0.385), (0.206, 0.300, 0.215), ("spine_01", "spine_02"), axis=(0, -1, 0.05), k=0.08),
        _blob((0, 0.26, 0.435), (0.196, 0.200, 0.192), ("pelvis",), k=0.08),
        _blob((0, 0.39, 0.410), (0.160, 0.100, 0.155), ("pelvis",), k=0.07),
        _blob((0, -0.20, 0.390), (0.180, 0.190, 0.190), ("spine_02",), k=0.08),
        # A soft dorsal line: the back rises from the shoulders to the rump.
        _cone((0, -0.24, 0.53), (0, 0.32, 0.578), 0.042, 0.052, ("spine_02", "spine_01", "pelvis"),
              aspect=(1.0, 2.4), k=0.08),
    ]


def _head():
    head = [
        _cone((0, -0.28, 0.440), (0, -0.462, 0.500), 0.175, 0.132, ("neck",), aspect=(1.05, 0.95), k=0.07),
        _blob((0, -0.505, 0.522), (0.118, 0.136, 0.110), ("head",), k=0.04),
        # The deep, blunt, square muzzle; its front is planed flat (see `_cuts`).
        _cone((0, -0.53, 0.472), (0, -0.735, 0.450), 0.113, 0.089, ("head",), aspect=(1.22, 0.96), k=0.04),
        _cone((0, -0.535, 0.402), (0, -0.705, 0.380), 0.058, 0.040, ("jaw",), aspect=(0.85, 1.05), k=0.012,
              group="jaw"),
        _cone((0, -0.53, 0.405), (0, -0.36, 0.360), 0.060, 0.105, ("jaw", "neck"), k=0.05, group="jaw"),
    ]
    for sign in (1, -1):
        head += [
            # Masseter cheeks of a grazing rodent.
            _blob((sign * 0.080, -0.565, 0.448), (0.048, 0.088, 0.062), ("head",), k=0.035),
            _blob((sign * 0.056, -0.530, 0.592), (0.034, 0.046, 0.022), ("head",), axis=(0, -1, -0.15), k=0.025),
            _blob((sign * 0.088, -0.560, 0.566), (0.0190, 0.0190, 0.0190), ("head",), k=0.004,
                  tags={"eye": sign}),
            _blob((sign * EAR[0][0], EAR[0][1] + 0.004, EAR[0][2] + 0.020), (0.011, 0.034, 0.031),
                  (f"ear_{'l' if sign > 0 else 'r'}",), axis=(0, -1, 0.0), k=0.014, tags={"ear": sign}),
        ]
    return head


def _cuts():
    cuts = [
        # A capybara's muzzle ends in a broad, softly rounded blunt face.
        Prim("plane", (0.0, -0.776, 0.0), axis=(0.0, -1.0, 0.0), k=0.026, subtract=True),
        # Soft anatomical lip crease that stays cleanly above runtime voxel resolution.
        _cone((0.0, -0.635, 0.398), MOUTH[1], MOUTH_HALF_GAP, MOUTH_HALF_GAP, (), aspect=(1.0, 8.5), k=0.010,
              subtract=True, tags={"mouth": True}),
    ]
    for sign in (1, -1):
        cuts.append(_blob((sign * 0.027, -0.776, 0.512), (0.0075, 0.011, 0.0085), (), axis=(sign * 0.4, -1, 0.3),
                          k=0.008, subtract=True))
    return cuts


def _toes(ball, sign, bones, group, spreads, length, radius):
    toes = []
    for spread in spreads:
        tip = (ball[0] + sign * spread, ball[1] - length, ball[2] - 0.010)
        toes.append(_cone((ball[0] + sign * spread * 0.4, ball[1] - 0.012, ball[2] - 0.004), tip, radius,
                          radius * 0.78, bones, k=0.010, group=group, tags={"nail": True}))
    # Partial webbing joins the toes near the palm or sole.
    toes.append(_blob((ball[0], ball[1] - length * 0.45, ball[2] - 0.008), (max(spreads) * 1.1, length * 0.38, 0.008),
                      bones, k=0.012, group=group))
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
        root = _blob(at("hip_joint", 0.020, -0.030, -0.070), (0.090, 0.150, 0.135), (upper, "pelvis"), k=0.07,
                     group=group, root=True)
        prims = [
            root,
            _blob(at("knee"), (0.072, 0.072, 0.072), (upper, lower), k=0.04, group=group),
            _cone(at("knee"), at("ankle"), 0.074, 0.040, (lower,), aspect=(1.0, 0.85), k=0.04, group=group),
            _blob(at("ankle", 0.0, 0.012, 0.0), (0.030, 0.040, 0.034), (lower, foot), k=0.02, group=group),
            _cone(at("ankle"), at("ball"), 0.036, 0.031, (foot,), aspect=(0.8, 1.2), k=0.02, group=group),
        ]
        prims += _toes(joints["ball"], sign, (toe,), group, (-0.020, 0.0, 0.020), 0.075, 0.0145)
        return prims
    root = _blob(at("hip_joint", 0.0, 0.020, 0.030), (0.080, 0.105, 0.120), (upper, "spine_02"), k=0.07,
                 group=group, root=True)
    prims = [
        root,
        _blob(at("knee"), (0.058, 0.058, 0.058), (upper, lower), k=0.035, group=group),
        _cone(at("knee"), at("ankle"), 0.057, 0.032, (lower,), aspect=(1.0, 0.9), k=0.035, group=group),
        _blob(at("ankle"), (0.031, 0.031, 0.031), (lower, foot), k=0.015, group=group),
        _cone(at("ankle"), at("ball"), 0.031, 0.028, (foot,), aspect=(0.8, 1.15), k=0.015, group=group),
    ]
    prims += _toes(joints["ball"], sign, (toe,), group, (-0.024, -0.008, 0.008, 0.024), 0.052, 0.0115)
    return prims


def _ear_notch(depth):
    """A torn V notch in the left ear's rim (elders, SR13)."""
    base, tip = EAR
    rim = (base[0] + 0.003, (base[1] + tip[1]) / 2 - 0.006, tip[2] + 0.010)
    return [_blob(rim, (0.020, 0.008 + 0.010 * depth, 0.012 + 0.016 * depth), (), axis=(0, -1, 0.6), k=0.002,
                  subtract=True)]


def primitives(ear_notch=0.0):
    """Union masses first, then the mouth and nostril cuts (and an elder's ear notch)."""
    prims = _trunk() + _head()
    for sign, side in ((1, "l"), (-1, "r")):
        prims += _limb("hind", sign, side) + _limb("fore", sign, side)
    prims += _cuts()
    if ear_notch > 0.0:
        prims += _ear_notch(ear_notch)
    return prims
