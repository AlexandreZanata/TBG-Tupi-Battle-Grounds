"""Besta Tupi: the starter hardwood crossbow with a recurved wooden prod (ADR-0028, ART-015).

A carved hardwood tiller shaped like a carbine stock (the musket's wrist, so
the trigger hand sits the same), a recurved wooden prod held in an iron
bracket and tipped with bone, a braided fibre string drawn back over a bone
rolling nut in an iron housing, a long iron trigger lever, a stitched
leather wrap where the support hand cradles the tiller, a bone butt plate,
and a hardwood bolt with leather vanes and a forged leaf head.

Gun-local layout: the bolt runs along -Y on top of the tiller (top at z = 0)
and the asset origin is then moved to the trigger palm (ART-015). Joints:
`crossbow_string` (latched at rest; the string blends linearly toward each
prod tip, so it lies straight between the tips after the full release
travel) and `crossbow_bolt` (hidden after the shot).
"""

from math import radians

from mathutils import Matrix, Vector

from . import flintlock_parts as fp
from .alpha_musket import GUN as MUSKET
from .weapon_geometry import Part, X, Y, Z, extrude, loft, palm_fingers, point, ring_ellipse, sight, tube_along

NAME = "Besta Tupi"
TEXTURES = {0: (2048, 2048, 512), 1: (512, 256, 128)}

STRING_Z = 0.0066                  # string and prod centre height above the tiller top
NUT_Y = -0.040                     # the string's latched (cocked) position
PROD_Y = -0.300                    # prod centre line at the bracket
PROD_SPAN = 0.290                  # half span to each string nock
BOLT_LENGTH = 0.222
BOLT_NOCK_Y = NUT_Y - 0.0030        # bolt butt just ahead of the latched string
BOLT_Z = 0.0058                     # shaft axis: riding clear of the leather wrap on the tiller top
BUTT_Y = 0.380
TRIGGER_Y = MUSKET.trigger_y

# Tiller head and lock seat, then the musket's wrist (the fitted grip) and a lighter butt.
STOCK = [
    (-0.330, 0.0000, -0.0250, 0.0148, 0.0118, 0.0050),
    (-0.318, 0.0000, -0.0272, 0.0158, 0.0124, 0.0060),
    (-0.200, 0.0000, -0.0260, 0.0131, 0.0114, 0.0064),
    (-0.100, 0.0000, -0.0300, 0.0150, 0.0126, 0.0068),
    (-0.050, 0.0000, -0.0372, 0.0172, 0.0134, 0.0070),
    (0.060, 0.0000, -0.0415, 0.0172, 0.0134, 0.0072),
    (0.088, -0.0005, -0.0430, 0.0160, 0.0128, 0.0080),
] + [s for s in MUSKET.stock if 0.10 < s[0] < 0.25] + [
    (0.252, -0.0112, -0.0980, 0.0200, 0.0132, 0.0094),
    (0.320, -0.0128, -0.1170, 0.0210, 0.0140, 0.0090),
    (0.372, -0.0150, -0.1300, 0.0214, 0.0144, 0.0085),
    (BUTT_Y, -0.0155, -0.1315, 0.0212, 0.0142, 0.0080),
]
STOCK_YS = (-0.330, -0.318, -0.28, -0.24, -0.200, -0.150, -0.100, -0.050, 0.0, 0.060, 0.088, 0.102, 0.118, 0.131,
            0.145, 0.158, 0.172, 0.190, 0.210, 0.238, 0.252, 0.285, 0.320, 0.350, 0.372, BUTT_Y)
LOD1_YS = (-0.330, -0.200, -0.050, 0.060, 0.118, 0.172, 0.210, 0.320, BUTT_Y)
WRAP = (-0.182, -0.122)
# Support palm on the wrapped tiller's lower left, fingers round its right side; (position, into, fingers),
# gun-local Blender axes, fitted with tools/assets/previews/weapon_hand_fit.py to CrossbowSupport (ART-015-I02).
SUPPORT = ((0.0043, -0.1653, -0.0321), (0.4187, 0.2422, 0.8752), (-0.8205, -0.3122, 0.4789))


def _bottom(y):
    return fp.interp(STOCK, y, 2)


def _prod_points(steps):
    """Prod centre line from the left tip through the bracket to the right tip, recurved at the ends."""
    points = []
    for k in range(-steps, steps + 1):
        x = PROD_SPAN * 1.04 * k / steps
        a = abs(x) / (PROD_SPAN * 1.04)
        back = 0.062 * a * a - 0.050 * max(0.0, (a - 0.80) / 0.20) ** 2
        points.append(Vector((x, PROD_Y + back, STRING_Z)))
    return points


def _prod_radii(points):
    """Half thickness along the bend: thick at the bracket, thin at the tips."""
    return [0.0060 - 0.0030 * abs(p.x) / (PROD_SPAN * 1.04) for p in points]


def _tips():
    """String nocks: on each limb a little short of its end."""
    points = _prod_points(40)
    return [points[2] + Y * 0.0020, points[-3] + Y * 0.0020]


def nut_point():
    return Vector((0.0, NUT_Y, STRING_Z))


def release_travel():
    """Forward travel of the string centre from the nut to the straight line between the nocks."""
    return NUT_Y - _tips()[0].y


# ---------------------------------------------------------------- parts

def _stock(lod):
    v0 = STOCK_YS[0]
    params = {"ring_mm": 2.0, "knots": 1.5, "handled": [(a - v0, b - v0) for a, b in ((0.09, 0.20), WRAP)],
              "carve": [] if lod else [(a - v0, b - v0, kind, period) for a, b, kind, period in
                                       ((0.256, 0.276, "zigzag", 0.010), (0.290, 0.320, "greca", 0.013),
                                        (0.332, 0.352, "zigzag", 0.010), (-0.290, -0.262, "diamond", 0.012))]}
    return fp.stock("tiller", STOCK, LOD1_YS if lod else STOCK_YS, None, params,
                    corner_segments=1 if lod else 3, importance=1.0)


def _prod(lod):
    points = _prod_points(6 if lod else 22)
    part = Part("prod", importance=1.1, sharp_deg=60.0)
    tube_along(part, points, _prod_radii(points), "wood", count=6 if lod else 10, up_hint=Z, power=3.0,
               aspect=2.0, params={"ring_mm": 1.6, "tone": 0.9})
    parts = [part]
    for side, end in () if lod else ((-1.0, points[0]), (1.0, points[-1])):
        inner = points[2] if side < 0 else points[-3]
        cap = Part(f"prod_tip_{'l' if side < 0 else 'r'}", importance=1.1, sharp_deg=60.0)
        span = [inner.lerp(end, t) for t in (0.0, 0.5, 1.0)] + [end + (end - inner).normalized() * 0.006]
        radii = [0.0026, 0.0027, 0.0026, 0.0012]
        tube_along(cap, span, radii, "bone", count=6 if lod else 10, up_hint=Z, power=3.0, aspect=2.3)
        parts.append(cap)
    bracket = fp.band("prod_bracket", PROD_Y - 0.014, PROD_Y + 0.014,
                      lambda y: [fp.stock_outline(STOCK, y, 1)[0], _prod_section(y)], (0.0, -0.008), "iron",
                      count=12 if lod else 28, margin=0.0014, importance=1.2)
    return parts + [bracket]


def _prod_section(y):
    """The prod's (x, z) footprint where the bracket closes over it."""
    half_h = 0.0060 * 2.0
    return [(-0.022, STRING_Z - half_h), (0.022, STRING_Z - half_h), (0.022, STRING_Z + half_h),
            (-0.022, STRING_Z + half_h)]


def _string(lod):
    """Nock to nut to nock: linear blend toward each tip keeps both halves straight at any travel."""
    left, right = _tips()
    nut = nut_point()
    fractions = (0.0, 0.94) if lod else (0.0, 0.2, 0.4, 0.6, 0.8, 0.94)
    stations = [(left.lerp(nut, t), t) for t in fractions] + [(nut, 1.0)]
    stations += [(right.lerp(nut, t), t) for t in reversed(fractions)]
    part = Part("string", joint="crossbow_string", importance=1.2, sharp_deg=70.0)
    rings = []
    for index, (centre, _) in enumerate(stations):
        before = stations[max(index - 1, 0)][0]
        after = stations[min(index + 1, len(stations) - 1)][0]
        side, up = frame_of(after - before)
        radius = 0.0021 if 0.9 < stations[index][1] else 0.0017
        rings.append(ring_ellipse(centre, side, up, radius, radius, 4 if lod else 6, 2.0, 0.0))
    ids = loft(part, rings, "fiber", params={"pitch_mm": 2.2})
    for ring_ids, (_, t) in zip(ids, stations):
        for index in ring_ids:
            part.weights[index] = {"crossbow_string": 1.0} if t >= 1.0 else (
                {"weapon_root": 1.0} if t <= 0.0 else {"crossbow_string": t, "weapon_root": 1.0 - t})
    return [part]


def frame_of(direction):
    side = direction.cross(Z).normalized()
    return side, side.cross(direction).normalized()


def _nut_housing(lod):
    """Iron cheek plates round a bone rolling nut whose two prongs hold the string."""
    plates = []
    # Low in front, where the string comes in over the tiller; raised behind the nut round its axle.
    outline = [(NUT_Y - 0.026, -0.006), (NUT_Y + 0.036, -0.006), (NUT_Y + 0.040, 0.0040), (NUT_Y + 0.022, 0.0125),
               (NUT_Y + 0.008, 0.0125), (NUT_Y + 0.0045, 0.0036), (NUT_Y - 0.026, 0.0030)]
    for side in (-1.0, 1.0):
        x = side * (fp.interp(STOCK, NUT_Y, 3) - 0.0028)
        plates.append(fp.plate(f"nut_cheek_{'l' if side > 0 else 'r'}", outline, x + side * 0.0014, 0.0028, "iron",
                               chamfer=0.0006 if not lod else 0.0, importance=1.3))
    if lod:
        return plates
    nut = Part("nut", importance=1.4, sharp_deg=50.0)
    axle = Vector((0.0, NUT_Y + 0.011, 0.0032))
    tube_along(nut, [axle - X * 0.0105, axle + X * 0.0105], [0.0088, 0.0088], "bone", count=14, up_hint=Z)
    prongs = fp.cross_plate("nut_prongs", [(-0.0060, 0.0040), (0.0060, 0.0040), (0.0058, 0.0118), (0.0030, 0.0128),
                                           (0.0016, 0.0092), (-0.0016, 0.0092), (-0.0030, 0.0128),
                                           (-0.0058, 0.0118)], NUT_Y + 0.0045, 0.0050, "bone", importance=1.4)
    pins = [fp.screw_head(f"nut_pin_{'l' if side > 0 else 'r'}",
                          Vector((side * (fp.interp(STOCK, NUT_Y, 3) + 0.0002), axle.y, axle.z)), X * side, 0.0026,
                          0.0012) for side in (-1.0, 1.0)]
    rear = fp.cross_plate("rear_sight", [(-0.0045, 0.0110), (0.0045, 0.0110), (0.0042, 0.0168), (0.0012, 0.0168),
                                         (0.0, 0.0150), (-0.0012, 0.0168), (-0.0042, 0.0168)], NUT_Y + 0.030,
                          0.0022, "iron", importance=1.4)
    return plates + [nut, prongs, rear] + pins


def _furniture(lod):
    bottom = lambda y: _bottom(y) - 0.0011  # noqa: E731
    front = [(y, bottom(y)) for y in (TRIGGER_Y - 0.115, TRIGGER_Y - 0.080, TRIGGER_Y - 0.045)]
    tail = [(y, bottom(y)) for y in (TRIGGER_Y + 0.050, TRIGGER_Y + 0.085, TRIGGER_Y + 0.125)]
    path = front + [(TRIGGER_Y + dy, dz) for dy, dz in MUSKET.guard_bow] + tail
    if lod:
        path = path[::2] + [path[-1]] if len(path) % 2 == 0 else path[::2]
    parts = [fp.strap("trigger_guard", path, 0.0048, 0.0019, "iron", count=4 if lod else 8, importance=1.1)]
    butt = fp.end_cap("butt_plate", (BUTT_Y - 0.008, BUTT_Y - 0.006, BUTT_Y + 0.002, BUTT_Y + 0.004),
                      lambda y, g: fp.stock_outline(STOCK, min(y, BUTT_Y), 1 if lod else 3, g)[0], "bone",
                      grow=0.0012, importance=1.1)
    parts.append(butt)
    if lod:
        return parts
    parts.append(fp.trigger("trigger", (TRIGGER_Y, _bottom(TRIGGER_Y) + 0.002), 0.026))
    parts.append(fp.band("grip_wrap", WRAP[0], WRAP[1], lambda y: [fp.stock_outline(STOCK, y, 3)[0]],
                         (0.0, -0.014), "leather", count=28, margin=0.0012, params={"stitch_u": (0.010, -0.010)},
                         importance=1.2))
    return parts


def _bolt(lod):
    """Hardwood bolt lying on the tiller: leather vanes, sinew binding and a forged leaf head."""
    radius = 0.0044
    nock = Vector((0.0, BOLT_NOCK_Y, BOLT_Z))
    shaft = Part("bolt", joint="crossbow_bolt", importance=1.3, sharp_deg=60.0)
    stations = ((0.0, radius * 0.85), (0.004, radius), (BOLT_LENGTH - 0.050, radius), (BOLT_LENGTH - 0.044,
                                                                                         radius * 0.80))
    rings = [ring_ellipse(nock - Y * d, X, Z, r, r, 6 if lod else 10, 2.0, -0.25) for d, r in stations]
    loft(shaft, rings, "wood", params={"tone": 0.8, "ring_mm": 1.2})
    head = Part("bolt_head", joint="crossbow_bolt", importance=1.3, sharp_deg=28.0)
    profile = ((BOLT_LENGTH - 0.046, 0.0040, 0.0040), (BOLT_LENGTH - 0.032, 0.0042, 0.0036),
               (BOLT_LENGTH - 0.026, 0.0105, 0.0022), (BOLT_LENGTH - 0.012, 0.0078, 0.0016),
               (BOLT_LENGTH, 0.0008, 0.0006))
    rings = [ring_ellipse(nock - Y * d, X, Z, w, t, 6 if lod else 8, 1.6, -0.25) for d, w, t in profile]
    loft(head, rings, "iron", params={"bright": True})
    parts = [shaft, head]
    if lod:
        return parts
    for index, angle in enumerate((0.0, 180.0, 270.0)):   # two flat vanes and one up
        radial = Matrix.Rotation(radians(angle), 3, "Y") @ X
        vane = Part(f"bolt_vane_{index}", joint="crossbow_bolt", importance=1.2, sharp_deg=40.0)
        outline = [(-0.0006, 0.004), (0.0060, 0.010), (0.0072, 0.040), (0.0010, 0.056), (-0.0006, 0.056)]
        origin = nock + radial * (radius - 0.0002)
        extrude(vane, outline, origin, radial, -Y, 0.0012, "leather", chamfer=0.0, params={"stitch_u": ()},
                cap_params={"stitch_u": ()})
        parts.append(vane)
    binding = Part("bolt_binding", joint="crossbow_bolt", importance=1.2, sharp_deg=60.0)
    rings = [ring_ellipse(nock - Y * d, X, Z, r, r, 10, 2.0, -0.25) for d, r in
             ((BOLT_LENGTH - 0.052, radius * 0.95), (BOLT_LENGTH - 0.050, radius + 0.0007),
              (BOLT_LENGTH - 0.040, radius + 0.0006), (BOLT_LENGTH - 0.038, 0.0040))]
    loft(binding, rings, "sinew", params={"pitch_mm": 1.0})
    return parts + [binding]


# ---------------------------------------------------------------- placement, rig and sockets

def primary_palm():
    return Vector(MUSKET.primary[0])


def offset():
    return -primary_palm()


def support_palm():
    if SUPPORT:
        return Vector(SUPPORT[0])
    y = 0.5 * (WRAP[0] + WRAP[1])
    return Vector((0.0, y, _bottom(y) - 0.0024))


def parts(lod=0):
    result = [_stock(lod)] + _prod(lod) + _string(lod) + _nut_housing(lod) + _furniture(lod) + _bolt(lod)
    shift = offset()
    for part in result:
        for vertex in part.verts:
            vertex += shift
    return result


def joints():
    shift = offset()
    return (("weapon_root", None, Vector()),
            ("crossbow_string", "weapon_root", nut_point() + shift),
            ("crossbow_bolt", "weapon_root", Vector((0.0, BOLT_NOCK_Y, BOLT_Z)) + shift))


def sockets():
    shift = offset()
    support = support_palm() + shift
    into, fingers = (Vector(SUPPORT[1]), Vector(SUPPORT[2])) if SUPPORT else (Z, -X)
    nut = nut_point()
    tip = Vector((0.0, BOLT_NOCK_Y - BOLT_LENGTH, BOLT_Z))
    rear = Vector((0.0, NUT_Y + 0.030, 0.0150))
    front = Vector((0.0, PROD_Y, STRING_Z + 0.0135))
    return {
        "socket_hand_primary": palm_fingers(Vector(), Vector(MUSKET.primary[1]), Vector(MUSKET.primary[2])),
        "socket_grip_right": point(Vector()),
        "socket_hand_support": palm_fingers(support, into, fingers),
        "socket_grip_left": point(support),
        "socket_sight": sight(rear + shift, front - rear),
        "socket_projectile_origin": point(tip + shift),
        "socket_reload_string": point(nut - Y * release_travel() + shift),
        "socket_reload_latch": point(nut + shift),
        "socket_reload_groove": point(Vector((0.0, BOLT_NOCK_Y - 0.0030, 0.0)) + shift),
    }


def describe():
    """Release: the string centre jumps forward (+Z in the asset frame) to the straight line between the nocks."""
    return {"joints": {"crossbow_string": {"translate": [0.0, 0.0, round(release_travel(), 3)]},
                       "crossbow_bolt": {"hide": True}}}
