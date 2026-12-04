"""Arco Longo de Ipe (Ipe Warbow): 1.45 m recurved hunting warbow of golden Ipe (ART-015).

Broad flat limbs that sweep back from a carved riser and recurve forward
into curved bone siyahs at the tips, sinew bindings at both fades, a
stitched leather riser wrap under the bow hand (the arrow rides on the
index finger), a braided fibre string, and an Ipe arrow with a forged leaf broadhead and
three barred Terror Bird feathers. Bigger and more worked than the plain
Explorer's Bow, held the same way: the grip section and both palm frames
follow the Explorer's Bow's (BowGrip and BowStringGrip).

Origin: the bow-hand (left) palm centre on the grip; the bow attaches at
`socket_weapon_left`. Blender authoring space: +Z up, target -Y, left +X.
"""

from math import degrees

from mathutils import Vector

from . import bow_parts, explorer_bow
from .bow_parts import BowLayout
from .weapon_geometry import Part, X, Y, Z, loft, palm, palm_fingers, point, ring_ellipse, sight

NAME = "Arco Longo de Ipe"
TEXTURES = {0: (1024, 1024, 512), 1: (512, 256, 128)}

# Palm frame fitted to BowGrip on this riser with weapon_hand_fit.py (ART-015-I02): the stave sits a little
# deeper in the web of the thumb than on the Explorer's Bow, the hand turned 14 degrees about the palm normal.
GRIP_INTO = Vector((-0.6978, -0.7131, -0.0683))
GRIP_FINGERS = Vector((0.7126, -0.7007, 0.0351))
GRIP_SHIFT = Vector((0.00272, -0.00272, 0.0011))
GRIP_CENTRE = explorer_bow.GRIP_CENTRE - Vector((GRIP_SHIFT.x, GRIP_SHIFT.y, 0.0))
CENTER_Z = explorer_bow.CENTER_Z - GRIP_SHIFT.z
TIP_UPPER, TIP_LOWER = 0.735, -0.715
HANDLE = explorer_bow.HANDLE
RISER = (-0.150, 0.110)             # carved riser ends where the limbs fade in
SIYAH = 0.105                       # bone tip length
STRING_PLANE_Y = 0.170
ARROW_Z = explorer_bow.ARROW_Z - GRIP_SHIFT.z
DRAW = 0.58


def _limb_t(h):
    if h > RISER[1]:
        return (h - RISER[1]) / (TIP_UPPER - RISER[1])
    if h < RISER[0]:
        return (RISER[0] - h) / (RISER[0] - TIP_LOWER)
    return 0.0


def _offset(h):
    """Braced centerline toward the archer (+Y): limbs sweep back, siyahs recurve toward the target."""
    t = _limb_t(h)
    return 0.150 * t * t - 0.085 * max(0.0, (t - 0.74) / 0.26) ** 2


def _limb_section(t):
    return 0.0195 + (0.0110 - 0.0195) * t, 0.0110 + (0.0068 - 0.0110) * t


def _section(h):
    """(half width, half depth): the explorer's hand section, a stout riser, wide flat limbs, slim siyahs."""
    if HANDLE[0] <= h <= HANDLE[1]:
        return explorer_bow._section(h)
    if RISER[0] <= h <= RISER[1]:
        edge, end = (HANDLE[1], RISER[1]) if h > 0 else (HANDLE[0], RISER[0])
        # The hand's section runs on 12 mm past the handle so the index finger and the heel stay clear.
        d, length = max(0.0, abs(h - edge) - 0.012), abs(end - edge) - 0.012
        if d < 0.025:
            k = d / 0.025
            return 0.0110 + 0.0045 * k, 0.0118 + 0.0040 * k
        s = (d - 0.025) / (length - 0.025)
        limb_w, limb_d = _limb_section(0.0)
        return 0.0155 + (limb_w - 0.0155) * s, 0.0158 + (limb_d - 0.0158) * s
    t = _limb_t(h)
    start = 1.0 - SIYAH / ((TIP_UPPER - RISER[1]) if h > 0 else (RISER[0] - TIP_LOWER))
    if t <= start:
        return _limb_section(t)
    s = (t - start) / (1.0 - start)
    limb_w, limb_d = _limb_section(start)
    return limb_w + (0.0066 - limb_w) * s, limb_d + (0.0060 - limb_d) * s


def _heights(lod):
    if lod:
        return [TIP_LOWER, -0.66, -0.56, -0.42, -0.28, RISER[0], HANDLE[0], -0.02, HANDLE[1], RISER[1], 0.25, 0.40,
                0.54, 0.64, 0.70, TIP_UPPER]
    lower = [TIP_LOWER, -0.711, -0.705, -0.700, -0.694, -0.688, -0.665, -0.64, -0.61, -0.58, -0.54, -0.49, -0.43,
             -0.37, -0.31, -0.25, -0.20, -0.175, RISER[0], -0.125, -0.10, HANDLE[0], -0.06, -0.04]
    upper = [-0.02, 0.0, 0.02, HANDLE[1], 0.055, 0.08, RISER[1], 0.135, 0.16, 0.20, 0.25, 0.31, 0.37, 0.43, 0.49,
             0.55, 0.60, 0.63, 0.66, 0.685, 0.708, 0.714, 0.720, 0.725, 0.731, TIP_UPPER]
    return lower + upper


def _nocks():
    return TIP_UPPER - 0.016, TIP_LOWER + 0.016


def _notch(h):
    for centre in _nocks():
        if abs(h - centre) < 0.0028:
            return 0.70
    return 1.0


def layout(lod=0):
    grip = GRIP_CENTRE.copy()
    stations = []
    for h in _heights(lod):
        half_w, half_d = _section(h)
        if lod == 0:
            half_w *= _notch(h)
        stations.append((h, half_w, half_d, _offset(h)))
    bow = BowLayout(grip=Vector((grip.x, grip.y, 0.0)), center_z=CENTER_Z, stations=stations,
                    pivots=(RISER[0] - 0.02, RISER[1] + 0.02), bend=0.30, nock=None, draw=DRAW)
    tips = []
    for h in _nocks():
        _, half_d = _section(h)
        tips.append(bow.centerline(h) + Y * (half_d * 0.6))
    bow.tip_upper, bow.tip_lower = tips
    arrow_x = grip.x + _section(ARROW_Z - CENTER_Z)[0] + 0.0050
    bow.nock = Vector((arrow_x, grip.y + STRING_PLANE_Y, ARROW_Z))
    bow.extra["arrow_x"] = arrow_x
    bow_parts.solve_draw(bow)
    return bow


def _stave_segments(heights):
    """Bone siyahs, carved riser, oiled Ipe limbs with chevron bands near the fades."""
    def first(limit):
        return min(i for i, h in enumerate(heights) if h >= limit)

    def last(limit):
        return max(i for i, h in enumerate(heights) if h <= limit)

    wood = {"ring_mm": 1.6, "knots": 2.0}
    chevrons = [(0.030, 0.046, "zigzag", 0.010), (0.060, 0.068, "zigzag", 0.008)]
    low_bone, high_bone = last(TIP_LOWER + SIYAH), first(TIP_UPPER - SIYAH)
    riser_low, riser_high = last(RISER[0]), first(RISER[1])
    lower_len = RISER[0] - (TIP_LOWER + SIYAH)
    return [(0, low_bone, "bone", {"carve": [(0.020, 0.034, "zigzag", 0.007)]}),
            (low_bone, riser_low, "wood", {**wood, "carve": [(lower_len - b, lower_len - a, k, p)
                                                             for a, b, k, p in chevrons]}),
            (riser_low, riser_high, "wood", {**wood, "tone": 0.88, "handled": ((0.11, 0.18),),
                                             "carve": [(0.012, 0.050, "greca", 0.012), (0.212, 0.250, "greca", 0.012)]}),
            (riser_high, high_bone, "wood", {**wood, "carve": chevrons}),
            (high_bone, len(heights) - 1, "bone", {"carve": [(0.072, 0.086, "zigzag", 0.007)]})]


def _bindings(bow, lod):
    if lod:
        return []
    parts = []
    for name, h0, h1 in (("binding_low", RISER[0] - 0.034, RISER[0] - 0.004), ("binding_high", RISER[1] + 0.004,
                                                                              RISER[1] + 0.034),
                         ("siyah_low", TIP_LOWER + SIYAH - 0.004, TIP_LOWER + SIYAH + 0.012),
                         ("siyah_high", TIP_UPPER - SIYAH - 0.012, TIP_UPPER - SIYAH + 0.004)):
        parts.append(bow_parts.collar(bow, name, h0, h1, 0.0012, 14, "sinew", {"pitch_mm": 1.3}, importance=1.1,
                                      steps=4))
    parts.append(bow_parts.collar(bow, "grip_wrap", HANDLE[0] + 0.006, HANDLE[1] - 0.006, 0.0015, 16, "leather",
                                  {"stitch_u": (0.0,)}, importance=1.5, steps=6))
    for h in _nocks():
        parts.append(bow_parts.collar(bow, f"string_loop_{'upper' if h > 0 else 'lower'}", h - 0.0035, h + 0.0035,
                                      0.0016, 10, "fiber", {"pitch_mm": 3.0}, importance=0.8))
    return parts


def _arrow(bow, lod):
    nock = bow.nock
    if lod:
        stations = [(0.0, 0.0040, "sinew"), (0.02, 0.0043, "wood"), (0.74, 0.0043, "wood"), (0.75, 0.0040, "wood")]
        shaft = bow_parts.arrow_shaft(nock, "arrow", stations, 5, "wood", {"wood": {"tone": 0.9}})
        feathers = bow_parts.fletching(nock, "feather", (0.0, 120.0, 240.0), 0.028, 0.110, 0.012, 0.0043,
                                       "feather", {"barred": 0.8}, thickness=0.0012,
                                       profile=((0.9, 0.15), (0.6, 0.8)))
        return [shaft, _broadhead(nock, 4, 0.745)] + feathers
    stations = [(0.0, 0.0032, "sinew"), (0.0025, 0.0042, "sinew"), (0.016, 0.0043, "sinew"), (0.0185, 0.0043, "wood"),
                (0.140, 0.0044, "wood"), (0.142, 0.0047, "sinew"), (0.150, 0.0047, "sinew"), (0.152, 0.0045, "wood"),
                (0.700, 0.0045, "wood"), (0.702, 0.0049, "sinew"), (0.726, 0.0049, "sinew"), (0.728, 0.0042, "wood"),
                (0.742, 0.0040, "wood")]
    params = {"wood": {"tone": 0.92, "ring_mm": 1.1}, "sinew": {"pitch_mm": 1.1}}
    shaft = bow_parts.arrow_shaft(nock, "arrow", stations, 8, "wood", params, importance=1.3)
    feathers = bow_parts.fletching(nock, "feather", (0.0, 120.0, 240.0), 0.024, 0.112, 0.0125, 0.0044,
                                   "feather", {"barred": 0.85, "bar_mm": 11.0}, importance=1.4)
    return [shaft, _broadhead(nock, 6, 0.738)] + feathers


def _broadhead(nock, count, base):
    """Forged iron leaf broadhead with a socket over the shaft, flat in the horizontal plane."""
    part = Part("broadhead", joint="bow_arrow", sharp_deg=28.0, importance=1.3)
    profile = ((base, 0.0046, 0.0046), (base + 0.012, 0.0044, 0.0040), (base + 0.016, 0.0120, 0.0018),
               (base + 0.040, 0.0094, 0.0014), (base + 0.062, 0.0008, 0.0006))
    rings = [ring_ellipse(bow_parts.shaft_point(nock, d), X, Z, w, t, count, 1.6, -0.25) for d, w, t in profile]
    loft(part, rings, "iron", params={"bright": True})
    return part


def parts(lod=0):
    bow = layout(lod)
    count = 8 if lod else 14
    result = [bow_parts.stave(bow, "stave", count, _stave_segments, {}, importance=1.0)]
    result += _bindings(bow, lod)
    if lod == 0:
        fractions = (0.0, 0.03, 0.25, 0.5, 0.75)
        result.append(bow_parts.bowstring(bow, "bowstring", 0.0017, 0.0023, 0.035, 6, fractions, importance=1.2))
    else:
        result.append(bow_parts.bowstring(bow, "bowstring", 0.0020, 0.0024, 0.03, 4, (0.0, 0.5), importance=1.0))
    result += _arrow(bow, lod)
    return result


def joints():
    bow = layout(0)
    return (
        ("weapon_root", None, Vector((0.0, 0.0, 0.0))),
        ("bow_limb_upper", "weapon_root", bow.pivot(True)),
        ("bow_limb_lower", "weapon_root", bow.pivot(False)),
        ("bow_string", "weapon_root", bow.nock),
        ("bow_arrow", "bow_string", bow.nock),
    )


def sockets():
    bow = layout(0)
    arrow_x = bow.extra["arrow_x"]
    string_hand = bow.nock + explorer_bow.STRING_HAND
    rest = Vector((arrow_x, bow.grip.y, ARROW_Z - 0.0042))
    return {
        "socket_hand_primary": palm_fingers(Vector(), GRIP_INTO, GRIP_FINGERS),
        "socket_grip_left": point((0.0, 0.0, 0.0)),
        "socket_hand_support": {**palm(string_hand, X, -Z), "parent": "bow_string"},
        "socket_grip_right": point(string_hand),
        "socket_arrow_rest": point(rest),
        "socket_sight": sight(Vector((arrow_x, bow.grip.y, ARROW_Z)), Vector((0.0, -1.0, 0.0))),
        "socket_projectile_origin": point(Vector((arrow_x, bow.grip.y - 0.045, ARROW_Z))),
    }


def describe():
    """Full-draw travels in the asset frame (see `explorer_bow.describe`)."""
    bow = layout(0)
    upper, lower = (round(degrees(bow.extra[key]), 2) for key in ("angle_upper", "angle_lower"))
    return {"joints": {"bow_string": {"translate": [0.0, 0.0, -round(bow.draw, 3)]},
                       "bow_limb_upper": {"rotate": [1.0, 0.0, 0.0], "degrees": -upper},
                       "bow_limb_lower": {"rotate": [1.0, 0.0, 0.0], "degrees": lower},
                       "bow_arrow": {"hide": True}}}
