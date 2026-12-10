"""American Old West frontier stock saddle: closed rigid shells shaped to the measured back (AF07, ART-008).

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with
the origin at the attachment point, the top of the back under the seat, so
`socket_saddle` places it without an offset (ART-007-I02). Features a thick
quilted frontier wool pad, rounded leather Western skirts, a deep scooped
stock seat with bold fork swells and high rolled Cheyenne cantle, rawhide-
wrapped roping horn, rolled cantle bedroll, twin rear leather saddlebags,
sweeping Western fenders, curved wood-and-iron stirrups, and forged brass/iron
rigging hardware. Every part is a closed, outward-wound shell (ART-003-I01).
"""

from math import cos, pi, radians, sin, tau

import bmesh
from mathutils import Vector

from generators import mounting

# The back modeled as two half-ellipses meeting at the widest line, widened
# enough so the rigid saddle clears dorsal flexion and upper-thigh swell across
# Idle, Walk, Run and Attack without floating (MOTION02).
WIDTH = mounting.BARREL_HALF_WIDTH_M + 0.034
UPPER = mounting.BARREL_UPPER_M + 0.022
LOWER = mounting.BARREL_LOWER_M
CENTER_Z = -UPPER

BLANKET_LIFT = 0.011
BLANKET_THICKNESS = 0.019
BLANKET_SPAN_DEG = 72.0
BLANKET_ALONG = (-0.285, 0.205)

SKIRT_SPAN_DEG = 53.0
SKIRT_ALONG = (-0.250, 0.205)
SKIRT_THICKNESS = 0.013

SEAT_SPAN_DEG = 40.0
SEAT_ALONG = (-0.215, 0.188)
POMMEL_RISE = 0.068
CANTLE_RISE = 0.088

HORN = {"y": -0.185, "base": 0.082, "top": 0.212, "radius": 0.027, "knob": 0.049}
GIRTH = {"y": -0.09, "width": 0.058, "thickness": 0.011, "segments": 18}
LEATHER = {"top": (0.215, 0.0, -0.115), "width": 0.040, "thickness": 0.008}
STIRRUP = {"x": 0.335, "y": 0.02, "tread_z": -0.665, "width": 0.132, "height": 0.130, "bar": 0.013}


def stirrup_x_for(width=WIDTH, min_x=STIRRUP["x"]):
    """Keep stirrups clear of wider mounts (Carnotaurus, Ankylosaurus, Titans) while matching Raptor."""
    return max(min_x, width + 0.048)


def sockets(
    width=WIDTH, stirrup_x=None, tread_z=STIRRUP["tread_z"], seat_lift=0.0, stirrup_flank_width=None,
):
    """Canonical unit-scale sockets in Blender space for seat, horn grip, and live two-bone leg IK."""
    flank = width if stirrup_flank_width is None else stirrup_flank_width
    sx = stirrup_x_for(flank, STIRRUP["x"] if stirrup_x is None else stirrup_x)
    tread_rest_z = tread_z + 0.016
    return {
        "socket_seat": (0.0, 0.0, mounting.SADDLE_SEAT_M + seat_lift),
        "socket_saddle_horn": (0.0, HORN["y"] + 0.015, HORN["top"] + seat_lift + 0.022),
        "socket_stirrup_left": (sx, STIRRUP["y"], tread_rest_z),
        "socket_stirrup_right": (-sx, STIRRUP["y"], tread_rest_z),
    }


# Atlas regions (u0, v0, u1, v1) of the one material's 1024 px PBR texture (texture.py).
REGIONS = {
    "blanket": (0.0, 0.5, 1.0, 1.0),
    "seat": (0.0, 0.0, 0.5, 0.5),
    "strap": (0.5, 0.0, 0.75, 0.5),
    "stirrup": (0.75, 0.0, 1.0, 0.28),
    "metal": (0.75, 0.28, 1.0, 0.5),
}


def back(theta, offset=0.0, width=WIDTH, upper=UPPER, lower=LOWER):
    """A point on the back's cross-section at `theta` from the top, pushed `offset` out."""
    center_z = -upper
    x = width * sin(theta)
    z = center_z + upper * cos(theta)
    if z < center_z:
        z = center_z + lower * cos(theta)
    normal = Vector((sin(theta) / width, 0.0, cos(theta) / (upper if z >= center_z else lower))).normalized()
    return Vector((x, 0.0, z)) + normal * offset, normal


class Builder:
    """Accumulate closed shells into one bmesh with one UV layer."""

    def __init__(self, regions=None):
        self.mesh = bmesh.new()
        self.uv = self.mesh.loops.layers.uv.new("UVMap")
        # Another rigid item (the barding) brings its own atlas regions.
        self.regions = regions or REGIONS

    def _face(self, verts, uvs):
        face = self.mesh.faces.new(verts)
        for loop, uv in zip(face.loops, uvs):
            loop[self.uv].uv = uv
        return face

    def slab(self, top, bottom, region):
        """Close a grid surface `top[i][j]` over `bottom[i][j]` into one shell.

        Rows run along i, columns along j; UVs spread the grid over `region`.
        """
        rows, cols = len(top), len(top[0])
        u0, v0, u1, v1 = self.regions[region]

        def uv(i, j):
            return (u0 + (u1 - u0) * j / (cols - 1), v0 + (v1 - v0) * i / (rows - 1))

        upper = [[self.mesh.verts.new(point) for point in row] for row in top]
        lower = [[self.mesh.verts.new(point) for point in row] for row in bottom]
        for i in range(rows - 1):
            for j in range(cols - 1):
                corners = ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))
                self._face([upper[a][b] for a, b in corners], [uv(a, b) for a, b in corners])
                self._face([lower[a][b] for a, b in reversed(corners)], [uv(a, b) for a, b in reversed(corners)])
        border = ([(0, j) for j in range(cols)] + [(i, cols - 1) for i in range(1, rows)]
                  + [(rows - 1, j) for j in range(cols - 2, -1, -1)] + [(i, 0) for i in range(rows - 2, 0, -1)])
        # Map cut edge thicknesses onto clean burnished dark leather border (zero stretched stitches!)
        ru0, rv0, ru1, rv1 = self.regions.get("strap", self.regions[region]) if region == "seat" else self.regions[region]
        rim = (ru0 + (ru1 - ru0) * 0.005, rv0 + (rv1 - rv0) * 0.05, ru0 + (ru1 - ru0) * 0.045, rv1 - (rv1 - rv0) * 0.05)
        for index, (a, b) in enumerate(border):
            c, d = border[(index + 1) % len(border)]
            t0, t1 = index / len(border), (index + 1) / len(border)
            uvs = [(rim[0], rim[1] + (rim[3] - rim[1]) * t) for t in (t0, t1)]
            uvs = [uvs[0], uvs[1], (rim[2], uvs[1][1]), (rim[2], uvs[0][1])]
            self._face([upper[a][b], upper[c][d], lower[c][d], lower[a][b]], uvs)

    def tube(self, rings, region, closed_loop=False):
        """Rings of equal vertex count joined in order; caps close an open tube."""
        u0, v0, u1, v1 = self.regions[region]
        count, sides = len(rings), len(rings[0])
        verts = [[self.mesh.verts.new(point) for point in ring] for ring in rings]
        spans = count if closed_loop else count - 1
        for i in range(spans):
            a, b = verts[i], verts[(i + 1) % count]
            for j in range(sides):
                k = (j + 1) % sides
                uvs = [(u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * i / spans),
                       (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * i / spans),
                       (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * (i + 1) / spans),
                       (u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * (i + 1) / spans)]
                self._face([a[j], a[k], b[k], b[j]], uvs)
        if not closed_loop:
            center = ((u0 + u1) / 2, (v0 + v1) / 2)
            self._face(list(reversed(verts[0])), [center] * sides)
            self._face(list(verts[-1]), [center] * sides)

    def box(self, center, half, region, axis_x=None, axis_y=None, axis_z=None):
        """Closed oriented hexahedron for buckles, loops, and leather keepers."""
        ax = axis_x or Vector((1.0, 0.0, 0.0))
        ay = axis_y or Vector((0.0, 1.0, 0.0))
        az = axis_z or Vector((0.0, 0.0, 1.0))
        hx, hy, hz = half
        ring0 = [
            center - ax * hx - ay * hy - az * hz,
            center + ax * hx - ay * hy - az * hz,
            center + ax * hx + ay * hy - az * hz,
            center - ax * hx + ay * hy - az * hz,
        ]
        ring1 = [p + az * (2.0 * hz) for p in ring0]
        self.tube([ring0, ring1], region)

    def disc(self, center, normal, radius, thickness, region, sides=10):
        """Closed domed Western concho / brass rivet disc oriented along `normal`."""
        n = normal.normalized()
        up = Vector((0.0, 0.0, 1.0)) if abs(n.z) < 0.9 else Vector((0.0, 1.0, 0.0))
        u = up.cross(n).normalized()
        v = n.cross(u).normalized()
        r0 = [center + (u * cos(tau * k / sides) + v * sin(tau * k / sides)) * radius for k in range(sides)]
        r1 = [p + n * (thickness * 0.65) for p in r0]
        r2 = [center + (u * cos(tau * k / sides) + v * sin(tau * k / sides)) * (radius * 0.45) + n * thickness
              for k in range(sides)]
        self.tube([r0, r1, r2], region)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def _blanket(build, profile):
    """Thick quilted frontier ranch saddle pad, contoured clear of rear hip flexion (MOTION02)."""
    span = radians(BLANKET_SPAN_DEG)
    rows, cols = 8, 12
    ys = [BLANKET_ALONG[0] + (BLANKET_ALONG[1] - BLANKET_ALONG[0]) * i / (rows - 1) for i in range(rows)]
    top, bottom = [], []
    for y in ys:
        rear_t = max(0.0, y / max(BLANKET_ALONG[1], 1e-4))
        local_span = span * (1.0 - 0.16 * rear_t)
        hip_flare = 0.018 * rear_t
        thetas = [local_span * (2 * j / (cols - 1) - 1) for j in range(cols)]
        top_row, bot_row = [], []
        for theta in thetas:
            frac = abs(theta) / max(local_span, 1e-4)
            # Subtle padded thickness bevel along the lower hem
            bevel = 1.0 - 0.22 * max(0.0, (frac - 0.80) / 0.20)
            lift = BLANKET_LIFT + hip_flare * frac
            p_bot, n = back(theta, lift, *profile)
            p_top = p_bot + n * (BLANKET_THICKNESS * bevel)
            top_row.append(p_top + Vector((0.0, y, 0.0)))
            bot_row.append(p_bot + Vector((0.0, y, 0.0)))
        top.append(top_row)
        bottom.append(bot_row)
    build.slab(top, bottom, "blanket")


def _skirt(build, profile, seat_lift=0.0):
    """Layered rounded Western leather saddle skirts resting cleanly over the quilted wool pad."""
    span = radians(SKIRT_SPAN_DEG)
    rows, cols = 8, 10
    base = BLANKET_LIFT + BLANKET_THICKNESS + 0.002 + seat_lift * 0.25
    top, bottom = [], []
    for i in range(rows):
        u_y = i / (rows - 1)
        y = SKIRT_ALONG[0] + (SKIRT_ALONG[1] - SKIRT_ALONG[0]) * u_y
        # Classic rounded Western skirt contour: softly tucked fore and aft corners
        corner = sin(pi * u_y) ** 0.28
        rear_t = max(0.0, y / max(SKIRT_ALONG[1], 1e-4))
        local_span = span * (0.76 + 0.24 * corner) * (1.0 - 0.10 * rear_t)
        hip_flare = 0.018 * rear_t
        thetas = [local_span * (2 * j / (cols - 1) - 1) for j in range(cols)]
        top_row, bot_row = [], []
        for theta in thetas:
            frac = abs(theta) / max(local_span, 1e-4)
            edge_taper = 1.0 - 0.30 * max(0.0, (frac - 0.78) / 0.22)
            p_bot, n = back(theta, base + hip_flare * frac, *profile)
            p_top = p_bot + n * (SKIRT_THICKNESS * edge_taper)
            top_row.append(p_top + Vector((0.0, y, 0.0)))
            bot_row.append(p_bot + Vector((0.0, y, 0.0)))
        top.append(top_row)
        bottom.append(bot_row)
    build.slab(top, bottom, "seat")


def _seat_height(theta, y, seat_lift=0.0):
    """Deep Western stock seat: bold rounded fork swells in front, scooped pocket, high dish cantle."""
    front = max(0.0, (SEAT_ALONG[0] + 0.115 - y) / 0.115)
    rear = max(0.0, (y - (SEAT_ALONG[1] - 0.120)) / 0.120)
    u_lat = theta / radians(SEAT_SPAN_DEG)
    across = max(0.0, 1.0 - u_lat * u_lat)
    # Western swells bulge outward across the front fork shoulders (`|u_lat| ~ 0.45`)
    swells = (0.55 + 0.55 * across + 0.28 * (1.0 - (abs(u_lat) - 0.45) ** 2 * 3.5)) * (front ** 1.55)
    # High dished cantle wraps behind the rider's pelvis
    cantle = (0.48 + 0.62 * across) * (rear ** 1.45)
    base_h = BLANKET_LIFT + BLANKET_THICKNESS + SKIRT_THICKNESS + 0.002 + seat_lift * 0.25
    dip = max(0.016, (mounting.SADDLE_SEAT_M + seat_lift) - base_h)
    return dip * (0.42 + 0.58 * across) + POMMEL_RISE * swells + CANTLE_RISE * cantle


def _seat(build, profile, seat_lift=0.0):
    """Sculpted Western leather stock seat, fork swells, high dish cantle, and Cheyenne cantle roll."""
    span = radians(SEAT_SPAN_DEG)
    rows, cols = 10, 10
    thetas = [span * (2 * j / (cols - 1) - 1) for j in range(cols)]
    ys = [SEAT_ALONG[0] + (SEAT_ALONG[1] - SEAT_ALONG[0]) * i / (rows - 1) for i in range(rows)]
    base = BLANKET_LIFT + BLANKET_THICKNESS + SKIRT_THICKNESS + 0.002 + seat_lift * 0.25
    top, bottom = [], []
    for y in ys:
        top_row, bottom_row = [], []
        for theta in thetas:
            point, normal = back(theta, base, *profile)
            point = point + Vector((0.0, y, 0.0))
            bottom_row.append(point)
            top_row.append(point + normal * max(0.014, _seat_height(theta, y, seat_lift)))
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "seat")

    # Thick rolled Cheyenne cantle binding lip along the top rim of the cantle + rounded front swell bolster.
    sides = 8
    for y_rim, roll_r, lift_bias, reg in (
        (SEAT_ALONG[1], 0.017, 0.004, "strap"),
        (SEAT_ALONG[0], 0.022, -0.002, "seat"),
    ):
        rings = []
        for j in range(cols):
            theta = thetas[j]
            pt, nrm = back(theta, base, *profile)
            center = pt + Vector((0.0, y_rim, 0.0)) + nrm * (_seat_height(theta, y_rim, seat_lift) + lift_bias)
            side_v = Vector((0.0, 1.0, 0.0))
            rad = roll_r * (0.68 + 0.32 * sin(pi * j / (cols - 1)))
            ring = [center + (nrm * cos(tau * k / sides) + side_v * sin(tau * k / sides)) * rad for k in range(sides)]
            rings.append(ring)
        build.tube(rings, reg)


def _horn(build, seat_lift=0.0):
    """Prominent rawhide-wrapped Western roping horn with mushroom cap and brass horn concho."""
    sides = 12
    z0 = HORN["base"] + seat_lift * 0.55
    zt = HORN["top"] + seat_lift
    y0 = HORN["y"]
    # Proud hourglass stock roping horn rising cleanly above the rounded front fork bolster
    profile = (
        (z0, y0 + 0.010, HORN["radius"] * 1.42),
        (z0 + (zt - z0) * 0.36, y0 + 0.002, HORN["radius"] * 1.05),
        (z0 + (zt - z0) * 0.66, y0 - 0.008, HORN["radius"] * 0.96),
        (zt - 0.022, y0 - 0.014, HORN["knob"] * 0.94),
        (zt - 0.007, y0 - 0.016, HORN["knob"]),
        (zt, y0 - 0.016, HORN["knob"] * 0.68),
    )
    rings = [
        [Vector((r * cos(tau * k / sides), yc + r * sin(tau * k / sides), z)) for k in range(sides)]
        for z, yc, r in profile
    ]
    build.tube(rings, "seat")

    # Rawhide dally-wrap collar band gripping the horn neck cleanly above the fork
    wrap_rings = [
        [
            Vector(((HORN["radius"] * 1.14) * cos(tau * k / sides),
                    y0 - 0.003 + (HORN["radius"] * 1.14) * sin(tau * k / sides),
                    z0 + (zt - z0) * f))
            for k in range(sides)
        ]
        for f in (0.42, 0.58, 0.72)
    ]
    build.tube(wrap_rings, "strap")

    # Small antiqued brass medallion inset at the top of the horn cap
    build.disc(Vector((0.0, y0 - 0.016, zt - 0.001)), Vector((0.0, 0.0, 1.0)),
               HORN["knob"] * 0.44, 0.005, "metal", sides=10)


def _bedroll_and_bags(build, profile, seat_lift=0.0):
    """Rolled Old West frontier canvas bedroll behind cantle + twin rear leather saddlebags."""
    width, upper, lower = profile
    # 1. Rolled canvas frontier bedroll tied across the rear skirt behind the cantle
    roll_y = SEAT_ALONG[1] + 0.052
    roll_r = 0.044
    half_span = radians(min(30.0, 26.0 * (WIDTH / max(width, 0.22))))
    segs = 7
    sides = 10
    rings = []
    base = BLANKET_LIFT + BLANKET_THICKNESS + SKIRT_THICKNESS + 0.046 + seat_lift * 0.65
    for i in range(segs):
        t = (2.0 * i / (segs - 1)) - 1.0
        theta = half_span * t
        pt, nrm = back(theta, base, *profile)
        center = pt + Vector((0.0, roll_y, 0.0))
        y_dir = Vector((0.0, 1.0, 0.0))
        # Soft end-roll taper
        end_scale = 0.90 if i in (0, segs - 1) else 1.0
        ring = [center + (y_dir * cos(tau * k / sides) + nrm * sin(tau * k / sides)) * (roll_r * end_scale)
                for k in range(sides)]
        rings.append(ring)
    build.tube(rings, "blanket")

    # Twin leather tie-straps cinching the bedroll with brass buckles on top
    for t in (-0.52, 0.52):
        theta = half_span * t
        pt, nrm = back(theta, base, *profile)
        center = pt + Vector((0.0, roll_y, 0.0))
        tangent = Vector((cos(theta), 0.0, -sin(theta))).normalized()
        y_dir = Vector((0.0, 1.0, 0.0))
        strap_rings = []
        for s_off in (-0.011, 0.011):
            strap_rings.append([
                center + tangent * s_off + (y_dir * cos(tau * k / sides) + nrm * sin(tau * k / sides)) * (roll_r + 0.005)
                for k in range(sides)
            ])
        build.tube(strap_rings, "strap")
        build.box(center + nrm * (roll_r + 0.008), (0.013, 0.012, 0.005), "metal",
                  axis_x=tangent, axis_y=y_dir, axis_z=nrm)

    # 2. Compact sculpted leather Western saddlebags on the upper-rear skirt flanks
    for side in (1, -1):
        bag_top, bag_bot = [], []
        th0, th1 = side * radians(35.0), side * radians(56.0)
        y0, y1 = 0.115, 0.210
        bag_base = BLANKET_LIFT + BLANKET_THICKNESS + SKIRT_THICKNESS + 0.005 + seat_lift * 0.25
        for i in range(4):
            vy = y0 + (y1 - y0) * i / 3
            row_t, row_b = [], []
            for j in range(4):
                th = th0 + (th1 - th0) * j / 3
                p_b, n = back(th, bag_base + 0.016, *profile)
                p_b = p_b + Vector((0.0, vy, 0.0))
                puff = 0.022 + 0.020 * sin(pi * i / 3) * sin(pi * j / 3)
                row_b.append(p_b)
                row_t.append(p_b + n * puff)
            bag_top.append(row_t)
            bag_bot.append(row_b)
        build.slab(bag_top, bag_bot, "seat")

        # Saddlebag closure buckle centered on outer flap
        mid_p, mid_n = back((th0 + th1) * 0.5, bag_base + 0.056, *profile)
        mid_p = mid_p + Vector((0.0, (y0 + y1) * 0.5, 0.0))
        tang = Vector((cos((th0 + th1) * 0.5), 0.0, -sin((th0 + th1) * 0.5))).normalized()
        build.box(mid_p, (0.014, 0.016, 0.006), "metal",
                  axis_x=tang, axis_y=Vector((0.0, 1.0, 0.0)), axis_z=mid_n)


def _girth_and_hardware(build, profile, girth_y=GIRTH["y"], seat_lift=0.0):
    """Heavy Western front cinch band under the belly + brass rigging D-rings & ornamental conchos."""
    start = radians(SKIRT_SPAN_DEG - 4.0)
    count = GIRTH["segments"]
    half = GIRTH["width"] / 2
    rings = []
    for index in range(count + 1):
        theta = start + (tau - 2 * start) * index / count
        inner, normal = back(theta, BLANKET_LIFT + 0.004, *profile)
        outer = inner + normal * GIRTH["thickness"]
        rings.append([
            inner + Vector((0.0, girth_y - half, 0.0)),
            outer + Vector((0.0, girth_y - half, 0.0)),
            outer + Vector((0.0, girth_y + half, 0.0)),
            inner + Vector((0.0, girth_y + half, 0.0)),
        ])
    build.tube(rings, "strap")

    # Forged brass rigging D-rings & buckles on left/right skirt cinch attachments + 4 Western rosette conchos
    base = BLANKET_LIFT + BLANKET_THICKNESS + SKIRT_THICKNESS + 0.006 + seat_lift * 0.25
    for side in (1, -1):
        # Heavy cinch rigging buckle / ring plate
        rig_p, rig_n = back(side * radians(47.0), base + 0.003, *profile)
        rig_p = rig_p + Vector((0.0, girth_y, 0.0))
        build.disc(rig_p, rig_n, 0.025, 0.009, "metal", sides=10)
        # Front swell concho & rear skirt concho
        for cy, cdeg, crad in ((-0.175, 33.0, 0.017), (0.140, 29.0, 0.016)):
            cp, cn = back(side * radians(cdeg), base + 0.010, *profile)
            cp = cp + Vector((0.0, cy, 0.0))
            build.disc(cp, cn, crad, 0.008, "metal", sides=10)


def _leather_and_stirrup(build, side, width, stirrup_x, tread_z):
    """Sweeping sculpted Western leather fender, stirrup leather hobble, and bell-arch wood/iron stirrup."""
    x_top = max(LEATHER["top"][0], width - 0.042)
    _, y_top, z_top = LEATHER["top"]
    tread = Vector((side * stirrup_x, STIRRUP["y"], tread_z))
    arch_top = tread + Vector((0.0, 0.0, STIRRUP["height"]))
    top = Vector((side * x_top, y_top, z_top))

    # 1. Wide sweeping Western leather fender tucked seamlessly up beneath the leather skirt
    fender_rows = 8
    fender_cols = 4
    f_top, f_bot = [], []
    for i in range(fender_rows):
        t = i / (fender_rows - 1)
        p = top.lerp(arch_top + Vector((0.0, 0.0, 0.028)), t)
        # Graceful cowboy fender silhouette: narrow tucked strap under skirt, sweeping wide calf guard, tapered hobble
        half_w = 0.024 + 0.048 * (sin(pi * (t ** 0.85)) ** 1.15)
        y_sweep = 0.026 * sin(pi * t)
        thick = 0.007 + 0.003 * sin(pi * t)
        # Curve smoothly around the flank outside the barrel before dropping to the stirrup
        out_flare = side * (0.024 * sin(pi * (t ** 0.65)))
        row_o, row_i = [], []
        for j in range(fender_cols):
            v = 2.0 * j / (fender_cols - 1) - 1.0
            curve_x = -side * 0.009 * (v * v)
            pt_in = Vector((p.x + out_flare + curve_x, p.y + y_sweep + v * half_w, p.z))
            pt_out = pt_in + Vector((side * thick, 0.0, 0.0))
            row_o.append(pt_out)
            row_i.append(pt_in)
        f_top.append(row_o)
        f_bot.append(row_i)
    build.slab(f_top, f_bot, "seat")

    # Heavy stirrup hobble strap + brass keeper buckle clamping just above the stirrup neck
    hobble_z = arch_top.z + 0.024
    hobble_c = Vector((side * stirrup_x, STIRRUP["y"], hobble_z))
    build.box(hobble_c, (0.014, 0.028, 0.016), "strap")
    build.box(hobble_c + Vector((side * 0.012, 0.0, 0.0)), (0.006, 0.020, 0.013), "metal")

    # 2. Authentic curved Western bell-arch wood & iron stirrup (closed loop in the X-Z plane)
    w, h, bar = STIRRUP["width"] / 2, STIRRUP["height"], STIRRUP["bar"]
    # 12-point smooth bell arch: wide flat footbed tread + curved wood shoulders + roller neck
    arch_pts = [
        (-w * 0.92, 0.0),
        (0.0, -0.004),
        (w * 0.92, 0.0),
        (w * 1.06, h * 0.16),
        (w * 1.02, h * 0.44),
        (w * 0.80, h * 0.72),
        (w * 0.44, h * 0.92),
        (w * 0.22, h),
        (-w * 0.22, h),
        (-w * 0.44, h * 0.92),
        (-w * 0.80, h * 0.72),
        (-w * 1.02, h * 0.44),
        (-w * 1.06, h * 0.16),
    ]
    corners = [tread + Vector((side * dx, 0.0, dz)) for dx, dz in arch_pts]
    middle = tread + Vector((0.0, 0.0, h * 0.46))
    rings = []
    for idx, corner in enumerate(corners):
        # Wide leather-wrapped Western footbed along bottom tread, slimmer bent-wood arch above
        is_tread = idx in (0, 1, 2)
        depth_y = bar * (3.35 if is_tread else 2.45)
        bar_r = bar * (1.15 if is_tread else 0.92)
        out = Vector((corner.x - middle.x, 0.0, corner.z - middle.z)).normalized() * bar_r
        depth = Vector((0.0, depth_y, 0.0))
        rings.append([corner - out - depth, corner + out - depth, corner + out + depth, corner - out + depth])
    build.tube(rings, "stirrup", closed_loop=True)

    # Forged iron roller bolt & side reinforcement collar at the stirrup neck
    build.box(arch_top + Vector((0.0, 0.0, 0.002)), (w * 0.34, bar * 2.8, bar * 1.1), "metal")


def mesh(
    width=WIDTH, upper=UPPER, lower=LOWER, girth_y=GIRTH["y"], stirrup_x=None,
    tread_z=STIRRUP["tread_z"], seat_lift=0.0, stirrup_flank_width=None,
):
    """The whole American Old West stock saddle as one triangulated bmesh with one UV layer."""
    profile = (width, upper, lower)
    build = Builder()
    _blanket(build, profile)
    _skirt(build, profile, seat_lift)
    _seat(build, profile, seat_lift)
    _horn(build, seat_lift)
    _bedroll_and_bags(build, profile, seat_lift)
    _girth_and_hardware(build, profile, girth_y, seat_lift)
    flank = width if stirrup_flank_width is None else stirrup_flank_width
    sx = stirrup_x_for(flank, STIRRUP["x"] if stirrup_x is None else stirrup_x)
    for side in (1, -1):
        _leather_and_stirrup(build, side, width, sx, tread_z)
    return build.finish()
