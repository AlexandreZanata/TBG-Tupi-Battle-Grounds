"""The raptor saddle: closed rigid shells shaped to the measured back (AF07, ART-008).

Authoring space is Blender's (+Z up, front toward -Y, left toward +X) with
the origin at the attachment point, the top of the back under the seat, so
`socket_saddle` places it without an offset (ART-007-I02). The blanket and
the seat follow the back's cross-section from `generators.mounting`; the
girth closes under the belly; leathers hang to stirrups a seated rider's
feet reach. Every part is a closed, outward-wound shell (ART-003-I01).
"""

from math import cos, radians, sin, tau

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
BLANKET_THICKNESS = 0.015
BLANKET_SPAN_DEG = 74.0
BLANKET_ALONG = (-0.27, 0.22)
SEAT_SPAN_DEG = 38.0
SEAT_ALONG = (-0.20, 0.17)
POMMEL_RISE = 0.062
CANTLE_RISE = 0.058
HORN = {"y": -0.185, "base": 0.08, "top": 0.175, "radius": 0.02, "knob": 0.032}
GIRTH = {"y": -0.09, "width": 0.055, "thickness": 0.009, "segments": 14}
LEATHER = {"top": (0.240, 0.0, -0.17), "width": 0.032, "thickness": 0.006}
STIRRUP = {"x": 0.335, "y": 0.02, "tread_z": -0.665, "width": 0.12, "height": 0.115, "bar": 0.012}


def stirrup_x_for(width=WIDTH, min_x=STIRRUP["x"]):
    """Keep stirrups clear of wider mounts (Carnotaurus, Ankylosaurus) while matching Raptor."""
    return max(min_x, width + 0.048)


def sockets(width=WIDTH, stirrup_x=None, tread_z=STIRRUP["tread_z"], seat_lift=0.0):
    """Canonical unit-scale sockets in Blender space for seat, horn grip, and live two-bone leg IK."""
    sx = stirrup_x_for(width, STIRRUP["x"] if stirrup_x is None else stirrup_x)
    tread_rest_z = tread_z + 0.016
    return {
        "socket_seat": (0.0, 0.0, mounting.SADDLE_SEAT_M + seat_lift),
        "socket_saddle_horn": (0.0, HORN["y"] + 0.015, HORN["top"] + seat_lift + 0.022),
        "socket_stirrup_left": (sx, STIRRUP["y"], tread_rest_z),
        "socket_stirrup_right": (-sx, STIRRUP["y"], tread_rest_z),
    }

# Atlas regions (u0, v0, u1, v1) of the one material's texture (texture.py).
REGIONS = {"blanket": (0.0, 0.5, 1.0, 1.0), "seat": (0.0, 0.0, 0.5, 0.5),
           "strap": (0.5, 0.0, 0.75, 0.5), "stirrup": (0.75, 0.0, 1.0, 0.5)}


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
        rim = (u0, v0, u0 + (u1 - u0) * 0.08, v1)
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
            for ring in (verts[0], verts[-1]):
                self._face(list(ring), [center] * sides)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def _blanket(build, profile):
    """Contoured saddle blanket: tapers slightly away from hind hip flexion (`y > 0`)
    so the thigh crest never clips the rear corner during Run or Attack (MOTION02)."""
    span = radians(BLANKET_SPAN_DEG)
    ys = [BLANKET_ALONG[0] + (0.16 - BLANKET_ALONG[0]) * i / 4 for i in range(5)]
    top, bottom = [], []
    for y in ys:
        rear_t = max(0.0, y / 0.16)
        local_span = span * (1.0 - 0.14 * rear_t)
        hip_flare = 0.018 * rear_t
        thetas = [local_span * (2 * j / 8 - 1) for j in range(9)]
        top.append([
            back(theta, BLANKET_LIFT + BLANKET_THICKNESS + hip_flare * (abs(theta) / max(local_span, 1e-4)), *profile)[0]
            + Vector((0.0, y, 0.0))
            for theta in thetas
        ])
        bottom.append([
            back(theta, BLANKET_LIFT + hip_flare * (abs(theta) / max(local_span, 1e-4)), *profile)[0]
            + Vector((0.0, y, 0.0))
            for theta in thetas
        ])
    build.slab(top, bottom, "blanket")


def _seat_height(theta, y, seat_lift=0.0):
    """Seat surface above the blanket: a dip behind the pommel, rising to the cantle."""
    front = max(0.0, (SEAT_ALONG[0] + 0.09 - y) / 0.09)
    rear = max(0.0, (y - (SEAT_ALONG[1] - 0.10)) / 0.10)
    across = 1.0 - (theta / radians(SEAT_SPAN_DEG)) ** 2
    dip = (mounting.SADDLE_SEAT_M + seat_lift) - (BLANKET_LIFT + BLANKET_THICKNESS)
    return dip * (0.35 + 0.65 * across) + POMMEL_RISE * front ** 1.6 + CANTLE_RISE * rear ** 1.4 * (0.4 + 0.6 * across)


def _seat(build, profile, seat_lift=0.0):
    span = radians(SEAT_SPAN_DEG)
    thetas = [span * (2 * j / 6 - 1) for j in range(7)]
    ys = [SEAT_ALONG[0] + (SEAT_ALONG[1] - SEAT_ALONG[0]) * i / 6 for i in range(7)]
    base = BLANKET_LIFT + BLANKET_THICKNESS + 0.001
    top, bottom = [], []
    for y in ys:
        top_row, bottom_row = [], []
        for theta in thetas:
            point, normal = back(theta, base, *profile)
            point = point + Vector((0.0, y, 0.0))
            bottom_row.append(point)
            top_row.append(point + normal * max(0.012, _seat_height(theta, y, seat_lift)))
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "seat")


def _horn(build, seat_lift=0.0):
    sides = 6
    profile = ((HORN["base"] + seat_lift * 0.5, HORN["radius"] * 1.3),
               (HORN["top"] + seat_lift - 0.02, HORN["radius"]),
               (HORN["top"] + seat_lift - 0.008, HORN["knob"]),
               (HORN["top"] + seat_lift, HORN["knob"] * 0.7))
    rings = [[Vector((radius * cos(tau * k / sides), HORN["y"] + radius * sin(tau * k / sides), z))
              for k in range(sides)] for z, radius in profile]
    build.tube(rings, "seat")


def _girth(build, profile, girth_y=GIRTH["y"]):
    """A band from the blanket's left edge, under the belly, to its right edge."""
    start = radians(BLANKET_SPAN_DEG - 6.0)
    count = GIRTH["segments"]
    half = GIRTH["width"] / 2
    rings = []
    for index in range(count + 1):
        theta = start + (tau - 2 * start) * index / count
        inner, normal = back(theta, BLANKET_LIFT + 0.004, *profile)
        outer = inner + normal * GIRTH["thickness"]
        rings.append([inner + Vector((0.0, girth_y - half, 0.0)), outer + Vector((0.0, girth_y - half, 0.0)),
                      outer + Vector((0.0, girth_y + half, 0.0)), inner + Vector((0.0, girth_y + half, 0.0))])
    build.tube(rings, "strap")


def _leather_and_stirrup(build, side, width=WIDTH, stirrup_x=None, tread_z=STIRRUP["tread_z"]):
    x = max(LEATHER["top"][0], width - 0.028)
    _, y, z = LEATHER["top"]
    sx = stirrup_x_for(width, STIRRUP["x"] if stirrup_x is None else stirrup_x)
    tread = Vector((side * sx, STIRRUP["y"], tread_z))
    bottom = tread + Vector((0.0, 0.0, STIRRUP["height"]))
    top = Vector((side * x, y, z))
    half_w, half_t = LEATHER["width"] / 2, LEATHER["thickness"] / 2
    rings = []
    for step in range(4):
        point = top.lerp(bottom, step / 3)
        rings.append([point + Vector((side * dx, dy, 0.0)) for dx, dy in
                      ((-half_t, -half_w), (half_t, -half_w), (half_t, half_w), (-half_t, half_w))])
    build.tube(rings, "strap")
    # The iron: a rectangular frame across the foot, in the x-z plane.
    w, h, bar = STIRRUP["width"] / 2, STIRRUP["height"], STIRRUP["bar"]
    corners = [tread + Vector((side * dx, 0.0, dz)) for dx, dz in ((-w, 0.0), (w, 0.0), (w * 0.7, h), (-w * 0.7, h))]
    middle = tread + Vector((0.0, 0.0, h / 2))
    depth = Vector((0.0, bar * 2.5, 0.0))
    rings = []
    for corner in corners:
        # Mitered section: across the bar in the frame's plane, and its depth along Y.
        out = Vector((corner.x - middle.x, 0.0, corner.z - middle.z)).normalized() * bar
        rings.append([corner - out - depth, corner + out - depth, corner + out + depth, corner - out + depth])
    build.tube(rings, "stirrup", closed_loop=True)


def mesh(width=WIDTH, upper=UPPER, lower=LOWER, girth_y=GIRTH["y"], stirrup_x=None, tread_z=STIRRUP["tread_z"], seat_lift=0.0):
    """The whole saddle as one triangulated bmesh with one UV layer."""
    profile = (width, upper, lower)
    build = Builder()
    _blanket(build, profile)
    _seat(build, profile, seat_lift)
    _horn(build, seat_lift)
    _girth(build, profile, girth_y)
    for side in (1, -1):
        _leather_and_stirrup(build, side, width, stirrup_x=stirrup_x, tread_z=tread_z)
    return build.finish()
