"""Bacamarte de Silex (Flint Blunderbuss): short heavy scattergun with a flared bell (ART-015).

A short browned iron barrel flaring into a wide bell muzzle with a brass
collar, a heavy dark full stock carved with stepped diamonds and a deep
fore-end, a bone butt plate and fore-end cap, two stitched leather
lashings round barrel and fore-end, brass band, pipe and guard. The
wrist, lock and palm frames are the musket's. Articulated: cock, frizzen
and the short ramrod stowed under the barrel, behind the bell.
"""

from . import flintlock_parts as fp
from . import long_gun
from .alpha_musket import GUN as MUSKET

NAME = "Bacamarte de Silex"
TEXTURES = {0: (2048, 2048, 512), 1: (512, 256, 128)}

_REAR = [s for s in MUSKET.stock if -0.13 < s[0] < 0.25]
BELL = (-0.372, -0.462)            # bell flare from y0 to the muzzle
LASHINGS = ((-0.262, -0.250), (-0.170, -0.158))


def _signature(gun, lod):
    """Brass bell collar and the two leather lashings."""
    if lod:
        return []
    parts = [fp.band("bell_collar", BELL[0] + 0.004, BELL[0] - 0.010, lambda y: [gun.barrel_shape(y)], (0.0, 0.0),
                     "brass", count=32, margin=0.0011, importance=1.2)]
    for index, (y0, y1) in enumerate(LASHINGS):
        parts.append(fp.band(f"lashing_{index}", y0, y1, gun.clasp, (0.0, -0.006), "leather", count=24,
                             margin=0.0016, params={"stitch_u": (0.004, -0.004)}, importance=1.2))
    return parts


GUN = long_gun.LongGun(
    stock=[
        (-0.330, 0.0005, -0.0360, 0.0168, 0.0160, 0.0070),
        (-0.318, 0.0012, -0.0368, 0.0178, 0.0168, 0.0076),
        (-0.220, 0.0018, -0.0372, 0.0186, 0.0172, 0.0080),
        (-0.150, 0.0026, -0.0380, 0.0196, 0.0178, 0.0082),
    ] + _REAR + [
        (0.258, -0.0105, -0.1080, 0.0228, 0.0150, 0.0098),
        (0.320, -0.0120, -0.1290, 0.0240, 0.0160, 0.0094),
        (0.362, -0.0140, -0.1400, 0.0244, 0.0164, 0.0088),
        (0.370, -0.0145, -0.1415, 0.0242, 0.0162, 0.0082),
    ],
    stock_ys=(-0.330, -0.318, -0.27, -0.22, -0.15, -0.12, -0.085, -0.060, 0.0, 0.060, 0.088, 0.102, 0.118, 0.131,
              0.145, 0.158, 0.172, 0.190, 0.210, 0.238, 0.258, 0.290, 0.320, 0.345, 0.362, 0.370),
    lod1_ys=(-0.330, -0.22, -0.085, 0.060, 0.118, 0.172, 0.210, 0.290, 0.370),
    barrel=[(0.000, 0.0190, 0.0), (-0.006, 0.0190, 0.0), (-0.0075, 0.0180, 0.0), (-0.120, 0.0172, 0.0),
            (-0.122, 0.0182, 0.5), (-0.130, 0.0182, 0.8), (-0.132, 0.0168, 1.0), (-0.300, 0.0160, 1.0),
            (BELL[0], 0.0164, 1.0), (-0.410, 0.0190, 1.0), (-0.435, 0.0228, 1.0), (-0.452, 0.0272, 1.0),
            (-0.459, 0.0300, 1.0), (BELL[1], 0.0306, 1.0)],
    bore=0.0110,
    bore_profile=((0.0008, 0.0285), (0.006, 0.0262), (0.022, 0.0214), (0.050, 0.0158), (0.085, 0.0118),
                  (0.120, 0.0110)),
    lock_flank=MUSKET.lock_flank,
    trigger_y=MUSKET.trigger_y,
    guard_bow=[(-0.030, -0.0480), (-0.020, -0.0600), (-0.006, -0.0700), (0.010, -0.0712), (0.026, -0.0640),
               (0.034, -0.0530)],
    # Deep fore-end: the rod runs below the bell's radius so it can slide straight out past the muzzle.
    rod=(-0.0352, -0.352, -0.120, 0.0042),
    pipes=[(-0.345, -0.325)],
    bands=[(-0.205, -0.191)],
    wrap=(),
    primary_y=MUSKET.primary_y,
    support_y=-0.200,
    rear_sight=(-0.090, 0.0225),
    front_sight=(-0.362, 0.0040, 0.016),
    rear_kind="buckhorn",
    carve=[(0.262, 0.286, "diamond", 0.016), (0.296, 0.322, "greca", 0.013), (0.332, 0.356, "diamond", 0.016)],
    handled=[(0.090, 0.175), (0.200, 0.300), (-0.290, -0.140)],
    nose_y=-0.330,
    butt_y=0.370,
    extras=[_signature],
    primary=MUSKET.primary,
    # Fitted with tools/assets/previews/weapon_hand_fit.py to LongWeaponSupport (ART-015-I02).
    support=((0.0181, -0.2002, -0.0517), (-0.643, -0.400, 0.653), (-0.754, 0.178, -0.633)),
)


def parts(lod=0):
    return GUN.parts(lod)


def joints():
    return GUN.joints()


def sockets():
    return GUN.sockets()


def describe():
    return GUN.describe()
