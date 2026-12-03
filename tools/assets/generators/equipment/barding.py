"""The raptor bone barding: reinforced leather caparisons on both flanks, lamellar bone plates
laced over them, and cords along the hems (ECO05, ART-008).

Same authoring space and back cross-section as the saddle (`saddle.back`): +Z up, front
toward -Y, left toward +X, origin at `socket_saddle` on top of the back, so it rides at that
socket without an offset and grows with the animal's Evolution scale. The caparison starts
under the saddle blanket's hem, the plates leave a gap where the saddle's girth passes, and
the rear edge rises toward the hip so the thigh's swing in Walk, Run and Attack clears it.
Every part is a closed, outward-wound shell (ART-003-I01).
"""

from math import cos, radians, sin

from mathutils import Vector

from . import saddle

# Atlas regions (u0, v0, u1, v1) of the one material's texture (barding_texture.py).
REGIONS = {"caparison": (0.0, 0.5, 1.0, 1.0), "plate": (0.0, 0.0, 0.5, 0.5),
           "lace": (0.5, 0.0, 1.0, 0.5)}

# The caparison: from under the blanket hem (74 degrees) down past the widest line.
CAPARISON = {"theta": (64.0, 114.0), "front": -0.28, "rear_top": 0.12, "rear_bottom": -0.02,
             "offset": (0.0030, 0.0095), "flare": 0.006}
# Two lamellar rows; the upper row lies over the lower one. Within the 800-triangle budget
# (ART-010) the plates are coarse shells; their rims and lacing holes are painted.
PLATE = {"rows": ((77.0, 89.0), (88.0, 100.0), (99.0, 111.0)), "length": 0.040, "gap": 0.004,
         "front": -0.27, "thickness": 0.0055, "bulge": 0.0035, "lift": 0.0035}
# The saddle's girth band (saddle.GIRTH) plus clearance: no plate crosses it.
GIRTH_GAP = (saddle.GIRTH["y"] - saddle.GIRTH["width"] / 2 - 0.008,
             saddle.GIRTH["y"] + saddle.GIRTH["width"] / 2 + 0.008)
CORD = {"radius": 0.0045, "sides": 4}


def _rear(theta_deg):
    """The caparison's rear edge at `theta_deg`: higher on the back, cut away toward the hip."""
    lo, hi = CAPARISON["theta"]
    t = (theta_deg - lo) / (hi - lo)
    return CAPARISON["rear_top"] + (CAPARISON["rear_bottom"] - CAPARISON["rear_top"]) * t


def _surface(side, theta_deg, y, offset, profile):
    point, normal = saddle.back(radians(theta_deg), offset, *profile)
    point = Vector((side * point.x, y, point.z))
    return point, Vector((side * normal.x, 0.0, normal.z))


def _caparison(build, side, profile):
    lo, hi = CAPARISON["theta"]
    inner, outer = CAPARISON["offset"]
    rows, cols = 5, 5
    top, bottom = [], []
    for i in range(rows):
        top_row, bottom_row = [], []
        for j in range(cols):
            theta = lo + (hi - lo) * j / (cols - 1)
            y = CAPARISON["front"] + (_rear(theta) - CAPARISON["front"]) * i / (rows - 1)
            # The hem hangs a little away from the belly, like stiff leather.
            flare = CAPARISON["flare"] * max(0.0, (j / (cols - 1) - 0.6) / 0.4) ** 2
            point, normal = _surface(side, theta, y, inner + flare, profile)
            bottom_row.append(point)
            top_row.append(point + normal * (outer - inner))
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "caparison")


def _plate(build, side, profile, theta_band, along, base):
    """One bone plate: a slab curved around the flank and domed along its middle."""
    (t0, t1), (y0, y1) = theta_band, along
    top, bottom = [], []
    for i in range(2):
        top_row, bottom_row = [], []
        for j in range(3):
            cu = j / 2
            theta = t0 + (t1 - t0) * cu
            y = y0 + (y1 - y0) * i
            point, normal = _surface(side, theta, y, base, profile)
            dome = PLATE["bulge"] * (1.0 - (2 * cu - 1) ** 2)
            bottom_row.append(point)
            top_row.append(point + normal * (PLATE["thickness"] + dome))
        top.append(top_row)
        bottom.append(bottom_row)
    build.slab(top, bottom, "plate")


def _plates(build, side, profile):
    """Lamellar rows front to back, skipping the girth and stopping short of the rear edge."""
    outer = CAPARISON["offset"][1]
    for r, band in enumerate(PLATE["rows"]):
        base = outer + PLATE["lift"] * (len(PLATE["rows"]) - r)
        rear = _rear(band[1]) - 0.012
        y = PLATE["front"]
        while y + PLATE["length"] <= rear:
            span = (y, y + PLATE["length"])
            if span[1] <= GIRTH_GAP[0] or span[0] >= GIRTH_GAP[1]:
                _plate(build, side, profile, band, span, base)
            y += PLATE["length"] + PLATE["gap"]


def _cord(build, points, normals):
    """A round cord along `points`, each ring square to the path and the surface normal."""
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


def _laces(build, side, profile):
    hi = CAPARISON["theta"][1]
    outer = CAPARISON["offset"][1]
    # The hem cord along the caparison's bottom edge; the other edges are tooled.
    hem_theta = hi - 1.5
    hem = [_surface(side, hem_theta, CAPARISON["front"] + (_rear(hem_theta) - CAPARISON["front"]) * k / 5,
                    outer + CAPARISON["flare"] + CORD["radius"], profile) for k in range(6)]
    _cord(build, [p for p, _ in hem], [n for _, n in hem])


def mesh(width=saddle.WIDTH, upper=saddle.UPPER, lower=saddle.LOWER):
    """The whole barding as one triangulated bmesh with one UV layer."""
    profile = (width, upper, lower)
    build = saddle.Builder(REGIONS)
    for side in (1, -1):
        _caparison(build, side, profile)
        _plates(build, side, profile)
        _laces(build, side, profile)
    return build.finish()
