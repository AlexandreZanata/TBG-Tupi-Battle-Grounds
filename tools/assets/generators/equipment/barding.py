"""The raptor bone barding: reinforced leather caparisons on both flanks, lamellar bone plates
laced over them, and cords along the hems (ECO05, ART-008).

Authoring space is the saddle's: +Z up, front toward -Y, left toward +X, origin at
`socket_saddle` on top of the back, so it rides at that socket without an offset and grows
with the animal's Evolution scale. The panels follow the flank of the published
`raptor_forest` body measured in that frame (`FLANK`, half-width by depth below the socket;
`tools/assets/previews/measure_flank.py` reprints it), with a clearance for breathing and
flexion. They run from the chest, ahead of the rider's legs, to before the hip, from under
the saddle blanket to above the belly; the rear edge rises so the thigh's swing in Walk, Run
and Attack clears it, the front edge stays behind the arm, and the plates leave a gap where
the saddle's girth passes. Every part is a closed, outward-wound shell (ART-003-I01).
"""

from math import cos, radians, sin

from mathutils import Vector

from . import saddle

# Atlas regions (u0, v0, u1, v1) of the one material's texture (barding_texture.py).
REGIONS = {"caparison": (0.0, 0.5, 1.0, 1.0), "plate": (0.0, 0.0, 0.5, 0.5),
           "lace": (0.5, 0.0, 1.0, 0.5)}

# The raptor's flank mid-body: (depth below the socket, half-width), both metres.
FLANK = ((-0.06, 0.163), (-0.14, 0.196), (-0.20, 0.226), (-0.26, 0.242), (-0.32, 0.240),
         (-0.38, 0.218), (-0.44, 0.190), (-0.50, 0.155))
# Toward the chest the body narrows: 88 % of mid-body at y = -0.40, full width from -0.25.
CHEST = (-0.40, 0.88, -0.25)
CLEARANCE = 0.028

CAPARISON = {"top": -0.16, "bottom": -0.47, "front": -0.45, "front_bottom": -0.39,
             "rear_top": 0.09, "rear_bottom": 0.0, "thickness": 0.006}
# Three lamellar rows from the blanket's hem down; upper rows lie over lower ones. Within the
# 800-triangle budget (ART-010) the plates are coarse shells; rims and lacing holes are painted.
PLATE = {"rows": ((-0.25, -0.32), (-0.31, -0.38), (-0.37, -0.44)), "length": 0.055,
         "gap": 0.005, "thickness": 0.006, "lift": 0.003}
# The saddle's girth band (saddle.GIRTH) plus clearance: no plate crosses it.
GIRTH_GAP = (saddle.GIRTH["y"] - saddle.GIRTH["width"] / 2 - 0.008,
             saddle.GIRTH["y"] + saddle.GIRTH["width"] / 2 + 0.008)
CORD = {"radius": 0.0045, "sides": 4}


def half_width(z, y):
    """The flank's half-width at depth `z` and station `y`, interpolated from `FLANK`."""
    points = FLANK
    if z >= points[0][0]:
        width = points[0][1]
    elif z <= points[-1][0]:
        width = points[-1][1]
    else:
        width = next(w0 + (w1 - w0) * (z - z0) / (z1 - z0)
                     for (z0, w0), (z1, w1) in zip(points, points[1:]) if z1 <= z <= z0)
    front, narrow, full = CHEST
    t = min(1.0, max(0.0, (y - front) / (full - front)))
    return width * (narrow + (1.0 - narrow) * t)


def _surface(side, z, y, offset):
    """A point `offset` outside the flank's clearance shell, and the outward normal there."""
    x = half_width(z, y) + CLEARANCE
    slope = (half_width(z + 0.01, y) - half_width(z - 0.01, y)) / 0.02
    normal = Vector((side * 1.0, 0.0, -slope)).normalized()
    return Vector((side * x, y, z)) + normal * offset, normal


def _edges(z):
    """Front and rear of the caparison at depth `z`: behind the arm, before the thigh."""
    t = (z - CAPARISON["top"]) / (CAPARISON["bottom"] - CAPARISON["top"])
    front = CAPARISON["front"] + (CAPARISON["front_bottom"] - CAPARISON["front"]) * t
    rear = CAPARISON["rear_top"] + (CAPARISON["rear_bottom"] - CAPARISON["rear_top"]) * t
    return front, rear


def _caparison(build, side):
    rows, cols = 5, 5
    top, bottom = [], []
    for i in range(rows):
        top_row, bottom_row = [], []
        for j in range(cols):
            z = CAPARISON["top"] + (CAPARISON["bottom"] - CAPARISON["top"]) * j / (cols - 1)
            front, rear = _edges(z)
            y = front + (rear - front) * i / (rows - 1)
            point, normal = _surface(side, z, y, 0.0)
            bottom_row.append(point)
            top_row.append(point + normal * CAPARISON["thickness"])
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "caparison")


def _plate(build, side, band, along, base):
    """One bone plate: a thin slab on the flank (its curve and rim are painted)."""
    (z0, z1), (y0, y1) = band, along
    top, bottom = [], []
    for i in range(2):
        top_row, bottom_row = [], []
        for j in range(2):
            z = z0 + (z1 - z0) * j
            y = y0 + (y1 - y0) * i
            point, normal = _surface(side, z, y, base)
            bottom_row.append(point)
            top_row.append(point + normal * PLATE["thickness"])
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "plate")


def _plates(build, side):
    """Lamellar rows front to back, skipping the girth and keeping inside the caparison."""
    rows = PLATE["rows"]
    count = 0
    for r, band in enumerate(rows):
        base = CAPARISON["thickness"] + PLATE["lift"] * (len(rows) - r)
        front = max(_edges(band[0])[0], _edges(band[1])[0]) + 0.012
        rear = min(_edges(band[0])[1], _edges(band[1])[1]) - 0.012
        y = front
        while y + PLATE["length"] <= rear:
            span = (y, y + PLATE["length"])
            if span[1] <= GIRTH_GAP[0] or span[0] >= GIRTH_GAP[1]:
                _plate(build, side, band, span, base)
                count += 1
                y += PLATE["length"] + PLATE["gap"]
            else:
                y = max(y + 0.01, GIRTH_GAP[1])
    return count


def _cord(build, points, normals):
    """A cord along `points`, each ring square to the path and the surface normal."""
    rings = []
    for index, (point, normal) in enumerate(zip(points, normals)):
        ahead = points[min(index + 1, len(points) - 1)] - points[max(index - 1, 0)]
        ahead.normalize()
        across = ahead.cross(normal).normalized()
        up = across.cross(ahead).normalized()
        ring = []
        for k in range(CORD["sides"]):
            angle = radians(360.0 * k / CORD["sides"])
            ring.append(point + (across * cos(angle) + up * sin(angle)) * CORD["radius"])
        rings.append(ring)
    build.tube(rings, "lace")


def _hem(build, side):
    """The hem cord along the caparison's bottom edge; the other edges are tooled."""
    z = CAPARISON["bottom"] + 0.006
    front, rear = _edges(z)
    run = [_surface(side, z, front + (rear - front) * k / 4,
                    CAPARISON["thickness"] + CORD["radius"]) for k in range(5)]
    _cord(build, [p for p, _ in run], [n for _, n in run])


def mesh():
    """The whole barding as one triangulated bmesh with one UV layer."""
    build = saddle.Builder(REGIONS)
    for side in (1, -1):
        _caparison(build, side)
        _plates(build, side)
        _hem(build, side)
    return build.finish()
