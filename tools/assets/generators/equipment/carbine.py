"""Carabina de Explorador (Explorer's Carbine): light 1.16 m frontier rifle for long shots (ART-015).

A slender browned octagon-to-round barrel with an open buckhorn rear sight
and a tall carved bone front blade, a light full stock of reddish hardwood
with stepped-diamond Tupi carving on the butt, bone butt plate and fore-end
cap, brass bands, pipes and guard, and two barred Terror Bird feathers
hanging from a leather thong under the fore-end. The wrist, lock and palm
frames are the musket's, so both long guns sit the same in the hand.
Articulated: cock, frizzen and the hardwood ramrod.
"""

from mathutils import Vector

from . import flintlock_parts as fp
from . import long_gun
from .alpha_musket import GUN as MUSKET

NAME = "Carabina de Explorador"
TEXTURES = {0: (2048, 2048, 512), 1: (512, 256, 128)}

# Wrist, lock panel and butt shared with the musket (the fitted grip); a lighter fore-end and shorter butt.
_REAR = [s for s in MUSKET.stock if -0.13 < s[0] < 0.25]
FEATHER_Y = -0.300


def _feathers(gun, lod):
    """Two barred feathers hanging back from a leather thong round the fore-end."""
    if lod:
        return []
    parts = [fp.band("feather_thong", FEATHER_Y - 0.006, FEATHER_Y + 0.006, gun.clasp, (0.0, -0.006), "leather",
                     count=24, margin=0.0014, params={"stitch_u": ()}, importance=1.1)]
    hang = fp.interp(gun.stock, FEATHER_Y, 2) - 0.0016
    for index, (x, length, back) in enumerate(((0.0040, 0.118, 0.30), (-0.0040, 0.102, 0.42))):
        along = Vector((0.0, back, -1.0)).normalized()
        across = Vector((0.0, -along.z, along.y))
        root = Vector((0.0, FEATHER_Y + 0.004 * index, hang))
        profile = ((0.0, 0.0012), (0.10, 0.0050), (0.45, 0.0088), (0.80, 0.0072), (0.95, 0.0035), (1.0, 0.0))
        left = [root + along * (t * length) + across * w for t, w in profile]
        right = [root + along * (t * length) - across * (w * 0.55) for t, w in reversed(profile[1:-1])]
        outline = [(p.y, p.z) for p in left + right]
        parts.append(fp.plate(f"feather_{index}", outline, x, 0.0012, "feather", chamfer=0.0,
                              params={"barred": 0.65, "bar_mm": 12.0}, importance=1.2, sharp=60.0))
    return parts


GUN = long_gun.LongGun(
    stock=[
        (-0.660, 0.0005, -0.0188, 0.0148, 0.0140, 0.0055),
        (-0.648, 0.0010, -0.0196, 0.0156, 0.0146, 0.0060),
        (-0.450, 0.0014, -0.0198, 0.0144, 0.0136, 0.0062),
        (-0.250, 0.0018, -0.0206, 0.0148, 0.0140, 0.0066),
        (-0.160, 0.0024, -0.0262, 0.0182, 0.0164, 0.0074),
    ] + _REAR + [
        (0.252, -0.0112, -0.0980, 0.0200, 0.0132, 0.0094),
        (0.320, -0.0128, -0.1170, 0.0210, 0.0140, 0.0090),
        (0.372, -0.0150, -0.1300, 0.0214, 0.0144, 0.0085),
        (0.380, -0.0155, -0.1315, 0.0212, 0.0142, 0.0080),
    ],
    stock_ys=(-0.660, -0.648, -0.60, -0.50, -0.40, -0.30, -0.25, -0.16, -0.12, -0.085, -0.060, 0.0, 0.060, 0.088,
              0.102, 0.118, 0.131, 0.145, 0.158, 0.172, 0.190, 0.210, 0.238, 0.252, 0.285, 0.320, 0.350, 0.372,
              0.380),
    lod1_ys=(-0.660, -0.40, -0.16, -0.085, 0.060, 0.118, 0.172, 0.210, 0.320, 0.380),
    barrel=[(0.000, 0.0160, 0.0), (-0.006, 0.0160, 0.0), (-0.0075, 0.0150, 0.0), (-0.140, 0.0142, 0.0),
            (-0.260, 0.0136, 0.0), (-0.262, 0.0146, 0.5), (-0.270, 0.0146, 0.8), (-0.272, 0.0134, 1.0),
            (-0.560, 0.0124, 1.0), (-0.760, 0.0118, 1.0), (-0.775, 0.0122, 1.0), (-0.780, 0.0122, 1.0)],
    bore=0.0078,
    lock_flank=MUSKET.lock_flank,
    trigger_y=MUSKET.trigger_y,
    guard_bow=MUSKET.guard_bow,
    rod=(-0.0200, -0.770, -0.125, 0.0038),
    pipes=[(-0.600, -0.578), (-0.420, -0.400), (-0.240, -0.220)],
    bands=[(-0.112, -0.100), (-0.520, -0.508)],
    wrap=(),
    primary_y=MUSKET.primary_y,
    support_y=-0.220,
    rear_sight=(-0.190, 0.0170),
    front_sight=(-0.760, 0.0064, 0.020),
    front_material="bone",
    rear_kind="buckhorn",
    carve=[(0.256, 0.276, "diamond", 0.014), (0.290, 0.316, "zigzag", 0.010), (0.330, 0.350, "diamond", 0.014),
           (-0.600, -0.584, "zigzag", 0.008)],
    handled=[(0.090, 0.175), (0.200, 0.290), (-0.300, -0.140)],
    nose_y=-0.660,
    butt_y=0.380,
    extras=[_feathers],
    primary=MUSKET.primary,
    # Fitted with tools/assets/previews/weapon_hand_fit.py to LongWeaponSupport (ART-015-I02).
    support=((-0.0045, -0.2166, -0.0439), (-0.526, -0.376, 0.763), (-0.839, 0.379, -0.391)),
)


def parts(lod=0):
    return GUN.parts(lod)


def joints():
    return GUN.joints()


def sockets():
    return GUN.sockets()


def describe():
    return GUN.describe()
