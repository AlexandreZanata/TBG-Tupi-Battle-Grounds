"""Shared gun parts (ART-015): stock, bored barrel, flintlock, furniture, sights and ramrod.

Parts are authored in gun-local Blender space: bore axis on the Y axis at
z = 0, breech face at y = 0, muzzle toward -Y, the lock on the right (-X).
A gun module then moves everything so the trigger palm sits at the origin.

Lock kinematics (rest = full cock, ready to fire): the cock turns forward
(top toward the muzzle, positive about +X) about its tumbler axle; the
frizzen turns forward about its pivot screw in front of the pan and
uncovers it. Both stop short of the pan and the stock.
"""

from math import cos, radians, sin, tau

from mathutils import Vector

from .weapon_geometry import Part, X, Y, Z, extrude, loft, ring_ellipse, rounded_rect, tube_along

COCK_FALL_DEG = 28.0
FRIZZEN_OPEN_DEG = 62.0


# ---------------------------------------------------------------- sections

def interp(stations, y, column):
    """Linear interpolation of a station column at y (stations sorted by y)."""
    if y <= stations[0][0]:
        return stations[0][column]
    for a, b in zip(stations, stations[1:]):
        if a[0] <= y <= b[0]:
            t = (y - a[0]) / (b[0] - a[0])
            return a[column] + (b[column] - a[column]) * t
    return stations[-1][column]


def stock_outline(stations, y, corner_segments=3, grow=0.0):
    """2D (x, z) outline of the stock section at y, optionally grown outward."""
    top, bottom = interp(stations, y, 1) + grow, interp(stations, y, 2) - grow
    half_w, top_w = interp(stations, y, 3) + grow, interp(stations, y, 4) + grow
    radius = interp(stations, y, 5) + grow
    centre, half_h = 0.5 * (top + bottom), 0.5 * (top - bottom)
    outline, fractions = rounded_rect(half_w, half_h, half_h, radius, corner_segments, top_w=top_w)
    return [(x, centre + z) for x, z in outline], fractions


def octagon(radius, round_blend=0.0, bevel=0.0016):
    """16-point (x, z) octagon with bevelled corners, flats on top, bottom and sides; blend 1 = round."""
    big = radius / cos(radians(22.5))
    corners = [Vector((big * cos(radians(-112.5 + 45.0 * k)), big * sin(radians(-112.5 + 45.0 * k))))
               for k in range(8)]
    points = []
    for k in range(8):
        corner = corners[k]
        for other in (corners[k - 1], corners[(k + 1) % 8]):
            p = corner + (other - corner).normalized() * bevel
            if round_blend > 0.0:
                p = p.lerp(p.normalized() * radius * 1.012, round_blend)
            points.append((p.x, p.y))
    return points[1:] + points[:1]


def circle(radius, count):
    return [(radius * cos(tau * (-0.25 + k / count)), radius * sin(tau * (-0.25 + k / count))) for k in range(count)]


def _ray(outline, origin, direction):
    """Distance from `origin` (inside the convex outline) to its boundary along `direction`."""
    best = 0.0
    ox, oz = origin
    dx, dz = direction
    for (ax, az), (bx, bz) in zip(outline, outline[1:] + outline[:1]):
        ex, ez = bx - ax, bz - az
        denom = dx * ez - dz * ex
        if abs(denom) < 1e-12:
            continue
        t = ((ax - ox) * ez - (az - oz) * ex) / denom
        s = ((ax - ox) * dz - (az - oz) * dx) / denom
        if t > 0.0 and -1e-9 <= s <= 1.0 + 1e-9:
            best = max(best, t)
    return best


def union_outline(shapes, centre, margin, count):
    """Star outline around the union of convex outlines that all contain `centre`, grown by margin."""
    out = []
    for k in range(count):
        angle = tau * (-0.25 + k / count)
        d = (cos(angle), sin(angle))
        r = max(_ray(shape, centre, d) for shape in shapes) + margin
        out.append((centre[0] + d[0] * r, centre[1] + d[1] * r))
    return out


def surface_point(shapes, centre, direction):
    """Point where a ray from `centre` leaves the union of the shapes (x, z)."""
    length = (direction[0] ** 2 + direction[1] ** 2) ** 0.5
    d = (direction[0] / length, direction[1] / length)
    r = max(_ray(shape, centre, d) for shape in shapes)
    return centre[0] + d[0] * r, centre[1] + d[1] * r


def shift(outline, dx=0.0, dz=0.0):
    return [(x + dx, z + dz) for x, z in outline]


def ring_at(y, outline):
    return [Vector((px, y, pz)) for px, pz in outline]


# ---------------------------------------------------------------- wood and barrel

def stock(name, stations, ys, segments, params, corner_segments=3, importance=1.0, joint="weapon_root",
          material="wood"):
    """Stock loft through stations [(y, top, bottom, half_w, top_w, radius)] sampled at `ys`."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=55.0)
    rings, fractions = [], ()
    for y in ys:
        outline, fractions = stock_outline(stations, y, corner_segments)
        rings.append(ring_at(y, outline))
    loft(part, rings, material, segments=segments, params=params, edges_u=fractions)
    return part


def barrel_section(radius, blend, round_count=0):
    return circle(radius, round_count) if round_count else octagon(radius, blend, min(0.0016, radius * 0.1))


def barrel(name, stations, bore_radius, bore_depth, *, joint="weapon_root", importance=1.0, round_count=0,
           x=0.0, z=0.0, params=None, bore_profile=()):
    """Barrel from stations [(y, apothem, round_blend)] breech -> muzzle, crowned and bored.

    `round_count` > 0 builds a plain round barrel with that many sides (LOD 1). `bore_profile`
    [(depth, radius)] replaces the straight bore behind the crown, e.g. a blunderbuss bell's funnel.
    """
    part = Part(name, joint=joint, importance=importance, sharp_deg=50.0)
    rings = [ring_at(y, shift(barrel_section(r, blend, round_count), x, z)) for y, r, blend in stations]
    muzzle_y, muzzle_r = stations[-1][0], stations[-1][1]
    inward = 1.0 if stations[-1][0] < stations[0][0] else -1.0
    lip = min(0.0012, (muzzle_r - (bore_profile[0][1] if bore_profile else bore_radius)) * 0.35)
    bore = bore_profile or ((0.0008, bore_radius + lip * 0.6), (0.0020, bore_radius), (bore_depth, bore_radius))
    for depth, radius in ((0.0, muzzle_r - lip),) + tuple(bore):
        rings.append(ring_at(muzzle_y + inward * depth, shift(barrel_section(radius, 1.0, round_count), x, z)))
    outer = len(stations)
    segments = [(0, outer + 1, "iron", params or {}), (outer + 1, len(rings) - 1, "iron", {"bore": True})]
    loft(part, rings, "iron", segments=segments)
    return part


def band(name, y0, y1, shapes_at, centre, material, *, count=20, margin=0.0012, params=None, importance=1.0,
         joint="weapon_root"):
    """A band clasping several sections (barrel + forend), chamfered at both ends."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=50.0)
    step = 0.0008 if y1 > y0 else -0.0008
    rings = [ring_at(y, union_outline(shapes_at(y), centre, grow, count))
             for y, grow in ((y0, margin * 0.35), (y0 + step, margin), (y1 - step, margin), (y1, margin * 0.35))]
    loft(part, rings, material, params=params)
    return part


def end_cap(name, ys, outline_at, material, *, grow=0.0010, params=None, importance=1.0):
    """Butt plate or fore-end cap over the end of a stock: rings follow `outline_at(y, grow)`."""
    part = Part(name, importance=importance, sharp_deg=50.0)
    rings = [ring_at(y, outline_at(y, grow * (0.4 if k in (0, len(ys) - 1) else 1.0))) for k, y in enumerate(ys)]
    loft(part, rings, material, params=params)
    return part


def sleeve(name, y0, y1, centre, inner, outer, material, *, count=12, joint="weapon_root", importance=1.0,
           params=None):
    """Hollow tube (ramrod pipe, aperture ring) along Y around `centre` (x, z), open both ends."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=50.0)
    c0, c1 = Vector((centre[0], y0, centre[1])), Vector((centre[0], y1, centre[1]))
    rings = [ring_ellipse(c0, X, Z, outer, outer, count), ring_ellipse(c1, X, Z, outer, outer, count),
             ring_ellipse(c1, X, Z, inner, inner, count), ring_ellipse(c0, X, Z, inner, inner, count)]
    loft(part, rings, material, closed=True, params=params)
    return part


# ---------------------------------------------------------------- flat parts

def plate(name, outline, x, thickness, material, *, joint="weapon_root", chamfer=0.0008, params=None,
          importance=1.0, sharp=35.0):
    """A flat part in the Y-Z plane (lock plate, cock, frizzen, trigger, blade), centred at `x`."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=sharp)
    extrude(part, outline, Vector((x, 0.0, 0.0)), Y, Z, thickness, material, chamfer=chamfer,
            params=params, cap_params=params)
    return part


def cross_plate(name, outline, y, thickness, material, *, joint="weapon_root", chamfer=0.0006, params=None,
                importance=1.0):
    """A flat part in the X-Z plane (sight stem, crossbow nut), centred at `y`."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=35.0)
    extrude(part, outline, Vector((0.0, y, 0.0)), X, Z, thickness, material, chamfer=chamfer,
            params=params, cap_params=params)
    return part


def screw_head(name, centre, axis, radius, height, material="iron", joint="weapon_root", count=10, importance=1.0):
    """A domed screw head standing on a surface along `axis`."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=60.0)
    side = axis.orthogonal().normalized()
    up = axis.cross(side).normalized()
    rings = [ring_ellipse(centre + axis * t, side, up, r, r, count, 2.0, 0.0)
             for t, r in ((-0.0006, radius), (height * 0.45, radius), (height * 0.85, radius * 0.72),
                          (height, radius * 0.30))]
    loft(part, rings, material, params={"bright": True})
    return part


def strap(name, path, half_width, half_thick, material, *, x=0.0, count=8, params=None, importance=1.0,
          joint="weapon_root"):
    """A flat strap (trigger guard, tang) along a path [(y, z)]; wide along X."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=50.0)
    points = [Vector((x, y, z)) for y, z in path]
    tube_along(part, points, [half_thick] * len(points), material, count=count, up_hint=X, start=0.0,
               params=params, power=3.0, aspect=half_width / half_thick)
    return part


def trigger(name, top, length, x=0.0, thickness=0.0048, importance=1.2, material="iron"):
    """A curved trigger blade hanging from `top` (y, z), bowed toward the muzzle."""
    y, z = top
    outline = [(y - 0.0030, z + 0.004), (y + 0.0040, z + 0.004), (y + 0.0042, z - length * 0.35),
               (y + 0.0010, z - length * 0.75), (y - 0.0035, z - length), (y - 0.0060, z - length * 0.96),
               (y - 0.0045, z - length * 0.70), (y - 0.0032, z - length * 0.30)]
    return plate(name, outline, x, thickness, material, chamfer=0.0007, params={"bright": True},
                 importance=importance)


def peep_sight(y, z_aperture, base_z, material, *, radius=0.0042, hole=0.0016, thickness=0.0024):
    """Tang diopter: a foot on the tang, a stem, and a ring aperture on top (line of sight along -Y)."""
    stem = cross_plate("rear_sight_stem", [(-0.0030, base_z - 0.001), (0.0030, base_z - 0.001),
                                           (0.0018, z_aperture - radius * 0.7), (-0.0018, z_aperture - radius * 0.7)],
                       y, thickness * 0.8, material, importance=1.4)
    ring = sleeve("rear_sight_ring", y - thickness * 0.5, y + thickness * 0.5, (0.0, z_aperture), hole, radius,
                  material, count=14, importance=1.4)
    foot = plate("rear_sight_foot", [(y - 0.010, base_z - 0.0012), (y + 0.010, base_z - 0.0012),
                                     (y + 0.008, base_z + 0.0012), (y - 0.008, base_z + 0.0012)], 0.0, 0.0070,
                 material, chamfer=0.0005, importance=1.4)
    return [stem, ring, foot]


def buckhorn_sight(name, y, base_z, notch_z, material, *, half_width=0.0085, thickness=0.0026, importance=1.4):
    """Open rear sight on the barrel: a dovetailed foot and two horns curling up round a V notch."""
    rise = notch_z - base_z
    outline = [(-half_width, base_z - 0.0012), (half_width, base_z - 0.0012), (half_width * 0.95, base_z + rise * 0.6),
               (half_width * 0.80, base_z + rise * 2.3), (half_width * 0.55, base_z + rise * 2.1),
               (half_width * 0.16, base_z + rise * 1.25), (0.0, notch_z), (-half_width * 0.16, base_z + rise * 1.25),
               (-half_width * 0.55, base_z + rise * 2.1), (-half_width * 0.80, base_z + rise * 2.3),
               (-half_width * 0.95, base_z + rise * 0.6)]
    return cross_plate(name, outline, y, thickness, material, importance=importance)


def blade_sight(name, y, base_z, height, length, material, x=0.0, thickness=0.0018, joint="weapon_root"):
    """Front sight: a low rounded blade on a short base."""
    outline = [(y - length * 0.5, base_z - 0.0012), (y + length * 0.5, base_z - 0.0012),
               (y + length * 0.35, base_z + height * 0.55), (y + length * 0.05, base_z + height),
               (y - length * 0.15, base_z + height), (y - length * 0.4, base_z + height * 0.45)]
    return plate(name, outline, x, thickness, material, chamfer=0.0004, importance=1.4, joint=joint)


def path_loft(name, stations, material, *, corner_segments=3, params=None, importance=1.0, joint="weapon_root"):
    """A loft along a bending path in the Y-Z plane: stations [(y, z, half_w, up, down, radius, top_w)].

    Rings stand perpendicular to the path; `up` is measured toward X x tangent
    (the comb or back-strap side), so a stock can run straight and bend into a grip.
    """
    part = Part(name, joint=joint, importance=importance, sharp_deg=55.0)
    rings, fractions = [], ()
    points = [Vector((0.0, s[0], s[1])) for s in stations]
    for k, (y, z, half_w, up, down, radius, top_w) in enumerate(stations):
        tangent = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        normal = X.cross(tangent).normalized()
        centre = points[k] + normal * (0.5 * (up - down))
        outline, fractions = rounded_rect(half_w, 0.5 * (up + down), 0.5 * (up + down), radius, corner_segments,
                                          top_w=top_w)
        rings.append([centre + X * px + normal * pz for px, pz in outline])
    loft(part, rings, material, params=params, edges_u=fractions)
    return part, points


# ---------------------------------------------------------------- the lock

def lock_plate_outline(scale=1.0):
    pts = [(-0.074, -0.012), (-0.073, -0.006), (-0.069, -0.002), (-0.030, 0.000), (0.012, 0.000),
           (0.042, -0.002), (0.063, -0.007), (0.079, -0.013), (0.071, -0.018), (0.050, -0.022),
           (0.020, -0.025), (-0.020, -0.026), (-0.055, -0.024), (-0.069, -0.020), (-0.073, -0.016)]
    return [(y * scale, z * scale) for y, z in pts]


def _around(pivot, points, scale=1.0):
    return [(pivot[0] + y * scale, pivot[1] + z * scale) for y, z in points]


COCK_OUTLINE = (  # relative to the tumbler axle; y toward the butt, z up (swan neck, full cock)
    (0.0070, -0.0050), (0.0030, -0.0080), (-0.0035, -0.0078), (-0.0075, -0.0035), (-0.0080, 0.0030),
    (-0.0060, 0.0110), (-0.0035, 0.0190), (-0.0050, 0.0260), (-0.0110, 0.0310), (-0.0200, 0.0335),
    (-0.0275, 0.0345), (-0.0285, 0.0385), (-0.0150, 0.0400), (-0.0060, 0.0395), (0.0020, 0.0420),
    (0.0090, 0.0400), (0.0110, 0.0330), (0.0085, 0.0250), (0.0060, 0.0160), (0.0085, 0.0080),
    (0.0105, 0.0010),
)
FRIZZEN_OUTLINE = (  # relative to the frizzen pivot screw
    (-0.0040, -0.0040), (0.0010, -0.0045), (0.0055, -0.0015), (0.0095, 0.0090), (0.0210, 0.0095),
    (0.0355, 0.0095), (0.0365, 0.0118), (0.0345, 0.0138), (0.0240, 0.0140), (0.0275, 0.0360),
    (0.0300, 0.0470), (0.0255, 0.0490), (0.0215, 0.0470), (0.0175, 0.0150), (0.0090, 0.0145),
    (0.0010, 0.0070), (-0.0045, 0.0010),
)
SPRING_OUTLINE = (  # frizzen spring, relative to the frizzen pivot: a tapered leaf lying forward
    (-0.0085, -0.0078), (-0.0310, -0.0080), (-0.0335, -0.0056), (-0.0310, -0.0032), (-0.0085, -0.0030),
)


class Lock:
    """A right-side flintlock on the stock flank at x = -flank; the pan is level with the bore.

    `scale` shrinks the whole lock for a pistol; `y` and `z` shift it along the gun.
    """

    def __init__(self, flank, scale=1.0, y=0.0, z=0.0, furniture="brass"):
        s = scale
        self.flank, self.scale, self.furniture, self.origin = flank, scale, furniture, (y, z)
        self.plate_x = -flank - 0.0015 * s
        self.cock_axle = Vector((-flank - 0.0072 * s, y + 0.040 * s, z - 0.008 * s))
        self.frizzen_pivot = Vector((-flank - 0.0098 * s, y - 0.031 * s, z - 0.005 * s))
        self.pan = (y - 0.020 * s, y + 0.004 * s, z - 0.004 * s, z + 0.004 * s)  # y_front, y_back, z_bottom, z_top

    def _plate_outline(self):
        y, z = self.origin
        return [(y + py, z + pz) for py, pz in lock_plate_outline(self.scale)]

    def parts(self, lod, importance=1.3):
        s = self.scale
        cock_yz = (self.cock_axle.y, self.cock_axle.z)
        frizzen_yz = (self.frizzen_pivot.y, self.frizzen_pivot.z)
        if lod:
            return [plate("lock_plate", self._plate_outline()[::2], self.plate_x, 0.004 * s, "iron", chamfer=0.0,
                          importance=importance),
                    plate("cock", _around(cock_yz, COCK_OUTLINE[::2], s), self.cock_axle.x, 0.0065 * s, "iron",
                          joint="flint_hammer", chamfer=0.0, importance=importance),
                    plate("frizzen", _around(frizzen_yz, FRIZZEN_OUTLINE[::2], s), self.frizzen_pivot.x, 0.012 * s,
                          "iron", joint="flint_frizzen", chamfer=0.0, importance=importance)]
        y0, y1, z0, z1 = self.pan
        pan_outline = [(y0, z1), (y0 + 0.001 * s, z0 + 0.002 * s), (y0 + 0.004 * s, z0), (y1 - 0.002 * s, z0),
                       (y1, z0 + 0.002 * s), (y1, z1 + 0.006 * s), (y1 - 0.0025 * s, z1 + 0.006 * s),
                       (y1 - 0.0025 * s, z1)]
        result = [plate("lock_plate", self._plate_outline(), self.plate_x, 0.004 * s, "iron",
                        importance=importance),
                  plate("pan", pan_outline, -self.flank - 0.0085 * s, 0.013 * s, self.furniture, chamfer=0.0006,
                        importance=importance),
                  plate("cock", _around(cock_yz, COCK_OUTLINE, s), self.cock_axle.x, 0.0065 * s, "iron",
                        joint="flint_hammer", chamfer=0.0009 * s, importance=importance * 1.2),
                  plate("frizzen", _around(frizzen_yz, FRIZZEN_OUTLINE, s), self.frizzen_pivot.x, 0.012 * s,
                        "iron", joint="flint_frizzen", chamfer=0.0008 * s, params={"bright": True},
                        importance=importance),
                  plate("frizzen_spring", _around(frizzen_yz, SPRING_OUTLINE, s), -self.flank - 0.006 * s,
                        0.005 * s, "iron", chamfer=0.0005 * s, importance=importance),
                  screw_head("frizzen_screw", self.frizzen_pivot + Vector((-0.0062 * s, 0.0, 0.0)), -X, 0.0026 * s,
                             0.0016 * s, joint="flint_frizzen", importance=importance),
                  screw_head("cock_screw", self.cock_axle + Vector((-0.0035 * s, 0.0, 0.0)), -X, 0.0034 * s,
                             0.0020 * s, joint="flint_hammer", importance=importance)]
        result += self._jaws(importance)
        y, z = self.origin
        for k, (py, pz) in enumerate(((-0.060, -0.012), (0.066, -0.012))):
            result.append(screw_head(f"plate_screw_{k}", Vector((self.plate_x - 0.002 * s, y + py * s, z + pz * s)),
                                     -X, 0.0024 * s, 0.0012 * s, importance=importance))
        return result

    def _jaws(self, importance):
        """Flint clamped between the lower and upper jaws, top-jaw screw standing on the cock."""
        s = self.scale
        ay, az, x = self.cock_axle.y, self.cock_axle.z, self.cock_axle.x
        flint = Part("flint", joint="flint_hammer", importance=importance * 1.2, sharp_deg=25.0)
        rings = [ring_ellipse(Vector((x, ay + dy * s, az + 0.0415 * s)), X, Z, hw * s, hh * s, 6, 1.4, -0.25)
                 for dy, hw, hh in ((-0.0170, 0.0090, 0.0030), (-0.0300, 0.0085, 0.0028), (-0.0365, 0.0080, 0.0010))]
        loft(flint, rings, "stone")
        jaw = [(ay + dy * s, az + dz * s) for dy, dz in
               ((-0.0270, 0.0447), (-0.0130, 0.0447), (-0.0080, 0.0475), (-0.0080, 0.0505), (-0.0270, 0.0500))]
        top_jaw = plate("top_jaw", jaw, x, 0.0058 * s, "iron", joint="flint_hammer", chamfer=0.0006 * s,
                        importance=importance)
        screw = Part("jaw_screw", joint="flint_hammer", importance=importance, sharp_deg=55.0)
        centre = Vector((x, ay - 0.0040 * s, az))
        rings = [ring_ellipse(centre + Z * h * s, X, -Y, r * s, r * s, 8, 2.0, 0.0)
                 for h, r in ((0.040, 0.0017), (0.0545, 0.0017), (0.0550, 0.0036), (0.0585, 0.0036),
                              (0.0600, 0.0022))]
        loft(screw, rings, "iron", params={"bright": True})
        return [flint, top_jaw, screw]

    def reload_points(self):
        """(pan centre, cock top) at rest."""
        y0, y1, z0, z1 = self.pan
        pan = Vector((-self.flank - 0.0085 * self.scale, 0.5 * (y0 + y1), z1 + 0.001))
        cock_top = self.cock_axle + Vector((0.0, -0.0040 * self.scale, 0.0600 * self.scale))
        return pan, cock_top


# ---------------------------------------------------------------- ramrod

def rod(name, axis_z, y_front, y_back, radius, *, joint="ramrod", tip="brass", body="wood", x=0.0, count=8,
        importance=1.0):
    """Ramrod along -Y: rod with a flared tip at the front and a small iron ferrule at the back."""
    part = Part(name, joint=joint, importance=importance, sharp_deg=60.0)
    stations = [(y_front, radius * 0.9, tip), (y_front + 0.0012, radius * 1.32, tip),
                (y_front + 0.012, radius * 1.30, tip), (y_front + 0.024, radius * 1.02, tip),
                (y_front + 0.026, radius, body), (y_back - 0.012, radius, "iron"), (y_back, radius * 0.8, "iron")]
    rings = [ring_ellipse(Vector((x, y, axis_z)), X, Z, r, r, count, 2.0, -0.25) for y, r, _ in stations]
    spans = [s[2] for s in stations[:-1]]
    segments, start = [], 0
    for k in range(1, len(spans) + 1):
        if k == len(spans) or spans[k] != spans[start]:
            segments.append((start, k, spans[start], {"tone": 0.8, "ring_mm": 1.2} if spans[start] == "wood" else {}))
            start = k
    loft(part, rings, tip, segments=segments)
    return part
