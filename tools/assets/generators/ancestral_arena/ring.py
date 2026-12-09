"""Stand sectors: plinth terrace, carved podium, seven tiers, promenade and the arcaded outer wall.

A sector is swept along the plan's ellipse between two cuts, so neighbouring sectors and the
gate cuts meet exactly. The outer face carries one arch per bay between proud piers, a
carved entablature, an attic and fang merlons; the podium carries banners, doorways and
braziers. Geometry is authored in Q1 coliseum metres around the sector's pivot.
"""

from math import atan2, ceil, hypot

from . import plan
from .decor import BANNERS, skull
from .mason import Mason

G = plan.GRADE
RISE = (plan.STANDS_TOP - plan.PODIUM_TOP) / 7
TREAD = 0.74
TIER_START = plan.PLINTH_DEPTH + 0.5
SPRING = 4.6
CORNICE = 7.4


def profile(lod):
    """Closed section (s, y, region of the edge to the next vertex), walkway edge to outer face."""
    f = plan.STANDS_FRONT
    p = [(f, G, "ashlar"), (f, plan.PLINTH_TOP, "paving")]
    if lod <= 1:
        # The carved band stands 4 cm proud so no three section points are collinear.
        p += [(plan.PLINTH_DEPTH, plan.PLINTH_TOP, "ashlar"), (plan.PLINTH_DEPTH, 1.85, "ashlar"),
              (plan.PLINTH_DEPTH - 0.04, 1.89, "frieze"), (plan.PLINTH_DEPTH - 0.04, plan.PODIUM_TOP, "paving")]
    else:
        p += [(plan.PLINTH_DEPTH, plan.PLINTH_TOP, "ashlar"), (plan.PLINTH_DEPTH, plan.PODIUM_TOP, "paving")]
    tiers = 7 if lod <= 2 else 3
    rise = (plan.STANDS_TOP - plan.PODIUM_TOP) / tiers
    tread = (plan.STANDS_DEPTH - 0.62 - TIER_START) / tiers
    for k in range(tiers):
        s, y = TIER_START + k * tread, plan.PODIUM_TOP + k * rise
        p += [(s, y, "ashlar"), (s, y + rise, "paving")]
    # The top tread runs on as the promenade to the attic wall.
    p += [(plan.STANDS_DEPTH, plan.STANDS_TOP, "ashlar"), (plan.STANDS_DEPTH, plan.WALL_TOP, "paving")]
    if lod <= 2:
        # Behind the arcade the face is a dark gallery set 5 cm back; spandrels and piers cover the rest.
        p += [(plan.FACADE_RECESS, plan.WALL_TOP, "ashlar"), (plan.FACADE_RECESS, 6.6, "shadow"),
              (plan.FACADE_RECESS - 0.05, 6.55, "shadow"), (plan.FACADE_RECESS - 0.05, G, "sand")]
    else:
        p += [(plan.FACADE_RECESS, plan.WALL_TOP, "ashlar"), (plan.FACADE_RECESS, G, "sand")]
    return p


class Sector:
    """Station geometry of one Q1 span of the ring."""

    def __init__(self, span):
        self.span = span

    def at(self, t, s):
        theta = plan.span_theta(self.span, s, t)
        x, z = plan.point(plan.RING, theta, s)
        return x, z

    def frame(self, t, s):
        """Point, unit tangent (increasing t) and unit outward normal on offset s."""
        x, z = self.at(t, s)
        x1, z1 = self.at(min(1.0, t + 0.002), s)
        x0, z0 = self.at(max(0.0, t - 0.002), s)
        tx, tz = x1 - x0, z1 - z0
        n = hypot(tx, tz)
        tx, tz = tx / n, tz / n
        return (x, z), (tx, tz), (tz, -tx)

    def length(self, s, steps=48):
        total, last = 0.0, self.at(0.0, s)
        for i in range(1, steps + 1):
            p = self.at(i / steps, s)
            total += hypot(p[0] - last[0], p[1] - last[1])
            last = p
        return total


def _bays(sector):
    # Bays never exceed 4.8 m, so the pointed arch and its keystone skull clear the cornice.
    return max(2, ceil(sector.length(plan.FACADE_RECESS) / 4.8))


def _stations(sector, lod):
    bays = _bays(sector)
    per = {0: 2, 1: 2, 2: 1}.get(lod, 0.5)
    return bays, max(2, int(bays * per) + 1)


def _sweep(m, sector, lod):
    prof = profile(lod)
    bays, count = _stations(sector, lod)
    rows = []
    for i in range(count):
        t = i / (count - 1)
        row = []
        for s, y, _ in prof:
            x, z = sector.at(t, s)
            row.append((x, y, z))
        rows.append(row)
    m.sweep(rows, [r for _, _, r in prof])
    return bays


def _yaw(tangent):
    return atan2(-tangent[1], tangent[0])


def _pier(m, sector, t, lod):
    (x, z), tan, nrm = sector.frame(t, plan.FACADE_RECESS)
    yaw = _yaw(tan)

    def at(d):
        return (x + nrm[0] * d, z + nrm[1] * d)

    px, pz = at(0.22)
    m.box((px, (G + plan.WALL_TOP) / 2, pz), (1.2, plan.WALL_TOP - G, 0.62), "ashlar", yaw, taper=0.82)
    if lod <= 2:
        bx, bz = at(0.3)
        m.box((bx, (G + 1.1) / 2, bz), (1.5, 1.1 - G, 0.85), "basalt", yaw)
        ix, iz = at(0.33)
        m.box((ix, SPRING - 0.18, iz), (1.45, 0.36, 0.86), "ashlar", yaw)
    if lod <= 1:
        cx, cz = at(0.3)
        m.box((cx, plan.WALL_TOP + 0.35, cz), (1.35, 0.7, 0.8), "basalt", yaw)


def _bay(m, sector, t0, t1, lod, index):
    """Pointed fang arch, spandrels, carved entablature, attic slit and basalt fang crown."""
    (ax, az), _, _ = sector.frame(t0, plan.FACADE_RECESS)
    (bx, bz), _, _ = sector.frame(t1, plan.FACADE_RECESS)
    width = hypot(bx - ax, bz - az)
    u = ((bx - ax) / width, (bz - az) / width)
    n = (u[1], -u[0])
    mid = ((ax + bx) / 2, (az + bz) / 2)
    half = width / 2
    opening = half - 0.6
    yaw = _yaw(u)

    def at(d, y):
        return (mid[0] + n[0] * d, y, mid[1] + n[1] * d)

    if lod <= 2:
        steps = {0: 5, 1: 3}.get(lod, 2)
        outer = m.pointed_arch((mid[0], SPRING, mid[1]), u, n, opening, 0.45, -0.05, 0.42, "ashlar", steps)
        apex = SPRING + outer[-1][1]
        left = [(-half, SPRING), (-half, CORNICE), (0.0, CORNICE)] + [(a, SPRING + b) for a, b in reversed(outer)]
        m.prism(left, (mid[0], 0.0, mid[1]), u, n, -0.1, 0.36, "ashlar")
        right = [(-a, b) for a, b in reversed(left)]
        m.prism(right, (mid[0], 0.0, mid[1]), u, n, -0.1, 0.36, "ashlar")
        if lod == 0:
            skull(m, at(0.5, apex - 0.3), u, n, 0.62)
        elif lod == 1:
            m.box(at(0.4, apex - 0.25), (0.6, 0.8, 0.5), "bone", yaw, taper=0.7)
    m.box(at(0.25, CORNICE + 0.4), (width + 0.02, 0.8, 0.6), "frieze", yaw)
    m.box(at(0.38, CORNICE + 0.95), (width + 0.3, 0.3, 0.85), "basalt", yaw)
    if lod <= 1:
        m.box(at(0.05, 9.6), (0.5, 1.5, 0.3), "shadow", yaw)
        m.box(at(0.2, 8.75), (1.2, 0.2, 0.44), "basalt", yaw)
    m.box(at(0.3, plan.WALL_TOP + 0.12), (width + 0.2, 0.24, 0.7), "basalt", yaw)
    teeth = 2 if lod <= 1 else (1 if lod == 2 else 0)
    for k in range(teeth):
        c = -half / 2 + k * half if teeth == 2 else 0.0
        hook = 0.12 if (index + k) % 2 else -0.12
        fang = [(c - 0.5, 0.0), (c + 0.5, 0.0), (c + 0.46, 0.9), (c + 0.2 + hook, 1.5), (c + hook * 1.6, 1.95),
                (c - 0.2 + hook, 1.5), (c - 0.46, 0.9)]
        m.prism(fang, (mid[0], plan.WALL_TOP + 0.24, mid[1]), u, n, -0.1, 0.5, "basalt")


def _podium(m, sector, t, lod, index):
    """Alternating hanging banners, dark doorways with skull lintels and podium braziers."""
    (x, z), tan, nrm = sector.frame(t, plan.PLINTH_DEPTH)
    yaw = _yaw(tan)
    inward = (-nrm[0], -nrm[1])

    def at(d, y):
        return (x + inward[0] * d, y, z + inward[1] * d)

    if index % 2 == 0:
        w, h = 1.3, 1.85
        cloth = BANNERS[(index // 2) % 3]
        poly = [(-w / 2, 0.0), (w / 2, 0.0), (w / 2, h), (-w / 2, h)]
        if lod == 0:
            poly = [(-w / 2, 0.25), (-0.2, 0.0), (0.0, 0.2), (0.2, 0.0), (w / 2, 0.25), (w / 2, h), (-w / 2, h)]
        m.prism(poly, at(0.0, plan.PODIUM_TOP - 0.1 - h), tan, inward, 0.02, 0.08, cloth, tile=(w, h))
        m.box(at(0.08, plan.PODIUM_TOP - 0.08), (w + 0.3, 0.07, 0.07), "bronze", yaw)
        if lod <= 1:
            bx, by, bz = at(-0.25, plan.PODIUM_TOP)
            m.lathe(bx, bz, [(0.0, 0.1), (0.3, 0.08), (0.38, 0.21), (0.55, 0.25), (0.6, 0.23)], "basalt", 10, y0=by)
            m.lathe(bx, bz, [(0.5, 0.2), (0.7, 0.15), (0.95, 0.05), (1.05, 0.0)], "fire", 8, y0=by)
    elif lod <= 1:
        m.box(at(0.03, 1.32), (1.4, 1.75, 0.1), "shadow", yaw)
        for side in (-1, 1):
            jx = x + tan[0] * side * 0.86 + inward[0] * 0.08
            jz = z + tan[1] * side * 0.86 + inward[1] * 0.08
            m.box((jx, 1.4, jz), (0.32, 1.95, 0.22), "basalt", yaw)
        m.box(at(0.12, 2.4), (2.1, 0.36, 0.3), "carved", yaw)
        if lod == 0:
            skull(m, at(0.32, 2.42), tan, inward, 0.55)


def _aisle(m, sector, t, lod):
    """Radial stair of half steps from the podium walk to the promenade."""
    tread = (plan.STANDS_DEPTH - 0.62 - TIER_START) / 7
    for k in range(7):
        s = TIER_START + k * tread - tread / 4
        (x, z), tan, _ = sector.frame(t, s)
        y = plan.PODIUM_TOP + k * RISE
        m.box((x, y + RISE / 4 - 0.05, z), (1.0, RISE / 2 + 0.1, tread / 2), "paving", _yaw(tan))


def _cheek(m, sector, at_end, lod):
    """Retaining wall closing a sector against a gate tunnel: full-depth base and an attic return."""
    t = 1.0 if at_end else 0.0
    kind, value = sector.span[1 if at_end else 0]
    thick = 0.7
    top = plan.STANDS_TOP + 0.6
    (ix, iz), _, _ = sector.frame(t, plan.STANDS_FRONT - 0.02)
    (ax, az), _, _ = sector.frame(t, plan.STANDS_DEPTH - 0.7)
    (ox, oz), _, _ = sector.frame(t, plan.FACADE_RECESS)
    if kind == "cut_z":
        zc = value + thick / 2
        m.box(((ix + ox) / 2, (G + top) / 2, zc), (abs(ox - ix), top - G, thick), "ashlar")
        m.box(((ax + ox) / 2, (top + plan.WALL_TOP + 0.3) / 2, zc), (abs(ox - ax), plan.WALL_TOP + 0.3 - top, thick),
              "ashlar")
    else:
        xc = value + thick / 2
        m.box((xc, (G + top) / 2, (iz + oz) / 2), (thick, top - G, abs(oz - iz)), "ashlar")
        m.box((xc, (top + plan.WALL_TOP + 0.3) / 2, (az + oz) / 2), (thick, plan.WALL_TOP + 0.3 - top, abs(oz - az)),
              "ashlar")


def _openings(m, sector, bays):
    """Far-LOD arcade: one dark arched opening per bay laid on the plain outer face."""
    for b in range(bays):
        (x, z), tan, nrm = sector.frame((b + 0.5) / bays, plan.FACADE_RECESS)
        half = sector.length(plan.FACADE_RECESS) / bays / 2 - 0.55
        poly = [(-half, 0.0), (half, 0.0), (half, SPRING), (half * 0.7, SPRING + half * 0.7), (0.0, SPRING + half),
                (-half * 0.7, SPRING + half * 0.7), (-half, SPRING)]
        m.prism(poly, (x, G + 0.6, z), tan, nrm, -0.02, 0.06, "shadow")


def stands(name, mirror):
    span = plan.SECTORS[name]

    def model(lod):
        px, pz = plan.sector_pivot(name)
        m = Mason(lod, mirror=mirror, origin=(px, 0.0, pz))
        sector = Sector(span)
        bays = _sweep(m, sector, lod)
        if lod <= 2:
            # A pier on a shared theta joint belongs to the sector that starts there.
            last = bays + (1 if span[1][0] != "theta" else 0)
            for b in range(last):
                _pier(m, sector, b / bays, lod)
            for b in range(bays):
                _bay(m, sector, b / bays, (b + 1) / bays, lod, b)
        else:
            _openings(m, sector, bays)
        if lod <= 1:
            for b in range(bays):
                _podium(m, sector, (b + 0.5) / bays, lod, b)
            for b in range(1, bays, 2):
                _aisle(m, sector, b / bays, lod)
        for at_end, (kind, _) in ((False, span[0]), (True, span[1])):
            if kind != "theta":
                _cheek(m, sector, at_end, lod)
        return m

    return model
