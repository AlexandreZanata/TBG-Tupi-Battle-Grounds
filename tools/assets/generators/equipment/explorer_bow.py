"""Arco de Explorador (Explorer's Bow): the starter's plain self bow (ART-015).

A 1.25 m stave of local hardwood, braced with a twisted sinew string, a
rawhide thong wound over the handle and simple side nocks at the tips. The
arrow is river cane with a hardwood foreshaft, a knapped flint point lashed
with sinew and three trimmed brown feathers. Humbler and straighter than the
carved, recurved Ipe warbow.

Origin: the bow-hand (left) palm centre on the grip, so the bow attaches at
`socket_weapon_left`. Blender authoring space: +Z up, target -Y, left +X.
"""

from math import degrees

from mathutils import Vector

from . import bow_parts
from .bow_parts import BowLayout
from .weapon_geometry import Part, X, Y, Z, loft, palm, palm_fingers, point, ring_ellipse, sight

NAME = "Arco de Explorador"
TEXTURES = {0: (1024, 1024, 512), 1: (512, 256, 128)}

CENTER_Z = 0.003
TIP_UPPER, TIP_LOWER = 0.600, -0.590
HANDLE = (-0.075, 0.035)
STRING_PLANE_Y = 0.1625          # brace: 14.5 cm from the grip's belly
ARROW_Z = 0.050          # on top of the bow hand's index finger
ARROW_LENGTH = 0.72
DRAW = 0.50
GRIP_INTO = Vector((-0.6999, -0.7135, -0.0335))   # palm normal: forward-right into the grip
GRIP_FINGERS = Vector((0.6797, -0.6797, 0.2757))  # fingers wrap forward-left around the grip
# Stave centre from the palm: inside BowGrip's finger loop, fitted with weapon_hand_fit.py (ART-015-I02).
GRIP_CENTRE = Vector((0.0059, -0.0207, 0.0))
# BowStringGrip hooks the string ~72 mm along the fingers and ~22 mm off the palm; the nock sits
# between index and middle, ~22 mm toward the index from the palm centre.
STRING_HAND = Vector((-0.0265, 0.0735, -0.022))


def _offset(h):
    """Braced centerline offset toward the archer (+Y), relative to the handle."""
    if h > HANDLE[1]:
        return 0.157 * ((h - HANDLE[1]) / (TIP_UPPER - 0.012 - HANDLE[1])) ** 2
    if h < HANDLE[0]:
        return 0.157 * ((HANDLE[0] - h) / (HANDLE[0] - TIP_LOWER - 0.012)) ** 2
    return 0.0


def _section(h):
    """(half width, half depth): narrow deep handle, wide flat limbs tapering to the tips."""
    if HANDLE[0] <= h <= HANDLE[1]:
        return 0.0110, 0.0118
    if h > 0:
        t = (h - HANDLE[1]) / (TIP_UPPER - HANDLE[1])
    else:
        t = (HANDLE[0] - h) / (HANDLE[0] - TIP_LOWER)
    if t < 0.10:
        k = t / 0.10
        return 0.0110 + (0.0162 - 0.0110) * k, 0.0118 + (0.0098 - 0.0118) * k
    k = (t - 0.10) / 0.90
    return 0.0162 + (0.0066 - 0.0162) * k, 0.0098 + (0.0056 - 0.0098) * k


def _heights(lod):
    if lod:
        return [TIP_LOWER, -0.55, -0.42, -0.28, -0.14, HANDLE[0], -0.02, HANDLE[1], 0.10, 0.24, 0.38,
                0.52, TIP_UPPER - 0.03, TIP_UPPER]
    lower = [TIP_LOWER, -0.586, -0.580, -0.5755, -0.5705, -0.565, -0.545, -0.51, -0.46, -0.40, -0.34,
             -0.28, -0.22, -0.17, -0.13, -0.10, HANDLE[0], -0.06, -0.04]
    upper = [-0.02, 0.0, 0.02, HANDLE[1], 0.05, 0.075, 0.11, 0.16, 0.22, 0.28, 0.34, 0.40, 0.46, 0.51,
             0.545, 0.565, 0.5805, 0.5855, 0.590, 0.596, TIP_UPPER]
    return lower + upper


def _notch(h):
    """Side nocks: a short waist cut into each tip, where the string loop sits."""
    for centre in (TIP_UPPER - 0.0145, TIP_LOWER + 0.0145):
        if abs(h - centre) < 0.0026:
            return 0.72
    return 1.0


def _grip_centre():
    """Stave centre at the palm height: inside the bow hand's finger loop."""
    return GRIP_CENTRE.copy()


def layout(lod=0):
    grip = _grip_centre()
    stations = []
    for h in _heights(lod):
        half_w, half_d = _section(h)
        if lod == 0:
            half_w *= _notch(h)
        stations.append((h, half_w, half_d, _offset(h)))
    bow = BowLayout(grip=Vector((grip.x, grip.y, 0.0)), center_z=CENTER_Z, stations=stations,
                    pivots=(HANDLE[0] - 0.035, HANDLE[1] + 0.035), bend=0.27, nock=None, draw=DRAW)
    tips = []
    for h in (TIP_UPPER - 0.0145, TIP_LOWER + 0.0145):
        _, half_d = _section(h)
        tips.append(bow.centerline(h) + Y * (half_d * 0.6))
    bow.tip_upper, bow.tip_lower = tips
    arrow_x = grip.x + _section(ARROW_Z - CENTER_Z)[0] + 0.0050
    bow.nock = Vector((arrow_x, grip.y + STRING_PLANE_Y, ARROW_Z))
    bow.extra["arrow_x"] = arrow_x
    bow_parts.solve_draw(bow)
    return bow


def _stave_segments(heights):
    first = min(i for i, h in enumerate(heights) if h >= HANDLE[0])
    last = max(i for i, h in enumerate(heights) if h <= HANDLE[1])
    wood = {"ring_mm": 2.2, "knots": 6.0}
    return [(0, first, "wood", {**wood, "tone": 1.0}), (first, last, "wood", {**wood, "handled": ((0.0, 1.0),)}),
            (last, len(heights) - 1, "wood", {**wood, "tone": 1.0})]


def _string_loops(bow):
    parts = []
    for h in (TIP_UPPER - 0.0145, TIP_LOWER + 0.0145):
        parts.append(bow_parts.collar(bow, f"string_loop_{'upper' if h > 0 else 'lower'}", h - 0.0035, h + 0.0035,
                                      0.0016, 10, "fiber", {"pitch_mm": 3.0}, importance=0.8))
    return parts


def _arrow(bow, lod):
    nock = bow.nock
    if lod:
        stations = [(0.0, 0.0040, "sinew"), (0.02, 0.0042, "cane"), (0.56, 0.0042, "wood"),
                    (0.675, 0.0040, "wood")]
        shaft = bow_parts.arrow_shaft(nock, "arrow", stations, 5, "cane", {"cane": {"nodes": (0.13, 0.30, 0.47)}})
        feathers = bow_parts.fletching(nock, "feather", (0.0, 120.0, 240.0), 0.025, 0.095, 0.011, 0.0042,
                                       "feather", {"barred": 0.5}, thickness=0.0012,
                                       profile=((0.9, 0.15), (0.6, 0.8)))
        head = _flint_point(nock, 4, 0.672)
        return [shaft, head] + feathers
    nodes = (0.13, 0.30, 0.47)
    stations = [(0.0, 0.0032, "sinew"), (0.0025, 0.0041, "sinew"), (0.018, 0.0042, "cane"), (0.0225, 0.0045, "sinew"),
                (0.0285, 0.0045, "cane"), (0.031, 0.0042, "cane")]
    for node in nodes:
        stations += [(node - 0.006, 0.0042, "cane"), (node, 0.0046, "cane"), (node + 0.006, 0.0042, "cane")]
    stations += [(0.116, 0.0042, "sinew"), (0.1185, 0.0045, "sinew"), (0.1245, 0.0045, "cane"),
                 (0.127, 0.0042, "cane")]
    stations.sort()
    stations += [(0.548, 0.0042, "sinew"), (0.551, 0.0047, "sinew"), (0.580, 0.0047, "wood"), (0.583, 0.0040, "wood"),
                 (0.655, 0.0037, "sinew"), (0.658, 0.0044, "sinew"), (0.676, 0.0042, "sinew"), (0.680, 0.0030, "sinew")]
    params = {"cane": {"nodes": nodes}, "wood": {"tone": 0.72, "ring_mm": 1.4}, "sinew": {"pitch_mm": 1.1}}
    shaft = bow_parts.arrow_shaft(nock, "arrow", stations, 8, "cane", params, importance=1.3)
    feathers = bow_parts.fletching(nock, "feather", (0.0, 120.0, 240.0), 0.026, 0.092, 0.0115, 0.0042,
                                   "feather", {"barred": 0.55, "bar_mm": 13.0}, importance=1.4)
    return [shaft, _flint_point(nock, 6, 0.668)] + feathers


def _flint_point(nock, count, base):
    """Leaf-shaped knapped flint point, flat in the horizontal plane."""
    part = Part("flint_point", joint="bow_arrow", sharp_deg=28.0, importance=1.2)
    profile = ((base, 0.0034, 0.0022), (base + 0.010, 0.0070, 0.0030), (base + 0.020, 0.0098, 0.0032),
               (base + 0.034, 0.0072, 0.0026), (base + 0.050, 0.0012, 0.0008))
    rings = [ring_ellipse(bow_parts.shaft_point(nock, d), X, Z, w, t, count, 1.6, -0.25) for d, w, t in profile]
    loft(part, rings, "stone")
    return part


def parts(lod=0):
    bow = layout(lod)
    count = 8 if lod else 14
    result = [bow_parts.stave(bow, "stave", count, _stave_segments, {}, importance=1.0)]
    if lod == 0:
        result.append(bow_parts.collar(bow, "grip_wrap", HANDLE[0] + 0.006, HANDLE[1] - 0.006, 0.0016, 16,
                                       "rawhide", {"pitch_mm": 8.0}, importance=1.5, steps=6))
        result += _string_loops(bow)
        fractions = (0.0, 0.03, 0.25, 0.5, 0.75)
        result.append(bow_parts.bowstring(bow, "bowstring", 0.0016, 0.0022, 0.035, 6, fractions, importance=1.2))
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
    string_hand = bow.nock + STRING_HAND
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
    """Full-draw travels in the asset frame (glTF: +Y up, +Z toward the target): the string comes back
    toward the archer, the upper limb tips back (negative about +X) and the lower limb forward."""
    bow = layout(0)
    upper, lower = (round(degrees(bow.extra[key]), 2) for key in ("angle_upper", "angle_lower"))
    return {"joints": {"bow_string": {"translate": [0.0, 0.0, -round(bow.draw, 3)]},
                       "bow_limb_upper": {"rotate": [1.0, 0.0, 0.0], "degrees": -upper},
                       "bow_limb_lower": {"rotate": [1.0, 0.0, 0.0], "degrees": lower},
                       "bow_arrow": {"hide": True}}}
