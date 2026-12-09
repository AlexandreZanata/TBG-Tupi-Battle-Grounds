"""Monumental stone sculptures of the arena's ancestral beasts on carved plinths.

Each figure stands in profile along local x on a plinth centred at the pivot and faces
the viewer at local +z with its head turned out. Bodies are lofted tubes in smooth
sandstone; plinths are basalt with a carved glyph band. Three originals: a roaring
tyrant, a long-necked titan and a horned frill-beast.
"""

from math import cos, radians, sin

from .decor import plinth, yaw_of
from .mason import Mason

STONE = "sand"


def _sides(lod, near=10):
    return {0: near, 1: max(6, near - 3)}.get(lod, 5)


def _spline(points, radii, lod):
    """Catmull-Rom resampling of a body path so bends and tapers stay below the crease angle."""
    steps = {0: 4, 1: 2}.get(lod, 1)
    if steps == 1:
        return points, radii
    n = len(points)
    out_p, out_r = [], []
    for i in range(n - 1):
        p0, p1, p2, p3 = points[max(0, i - 1)], points[i], points[i + 1], points[min(n - 1, i + 2)]
        for k in range(steps):
            t = k / steps
            t2, t3 = t * t, t * t * t
            out_p.append(tuple(0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3)
                               for a, b, c, d in zip(p0, p1, p2, p3)))
            out_r.append(radii[i] + (radii[i + 1] - radii[i]) * (3 * t2 - 2 * t3))
    return out_p + [points[-1]], out_r + [radii[-1]]


def _limb(m, points, radii, lod):
    m.tube(points, radii, STONE, _sides(lod, 10))


def _head(m, centre, size, turn_deg, lod, jaw=0.0, beak=False, teeth=False):
    """Lofted skull (length, height, width) turned `turn_deg` toward +z, with an optional
    open jaw, teeth along the upper jaw and a beaked snout."""
    t = radians(turn_deg)
    fwd = (cos(t), sin(t))
    x, y, z = centre
    lx, ly, lz = size
    sides = _sides(lod, 12)

    def at(u, dy=0.0):
        return (x + fwd[0] * u * lx, y + dy, z + fwd[1] * u * lx)

    # Skull: deep at the jaw joint, brow bump, then the snout narrowing (to a beak if asked).
    profile = [(-0.5, 0.0, 0.34), (-0.3, 0.06, 0.5), (0.0, 0.08, 0.47), (0.25, 0.02, 0.38),
               (0.45, -0.04, 0.16 if beak else 0.27), (0.52, -0.1 if beak else -0.06, 0.04 if beak else 0.16)]
    m.tube([at(u, dy * ly) for u, dy, _ in profile], [r * lz for _, _, r in profile], STONE, sides, squash=ly / lz)
    if jaw:
        drop = ly * 0.42
        jaw_pts = [at(-0.42, -drop * 0.6), at(0.0, -drop - jaw * 0.2), at(0.42, -drop - jaw * 0.45)]
        m.tube(jaw_pts, [0.34 * lz, 0.3 * lz, 0.16 * lz], STONE, max(6, sides - 2), squash=0.55)
        if teeth and lod == 0:
            side_dir = (-fwd[1], fwd[0])
            for k in range(4):
                u = 0.05 + 0.11 * k
                for side in (-1, 1):
                    rx = x + fwd[0] * u * lx + side_dir[0] * side * lz * 0.26
                    rz = z + fwd[1] * u * lx + side_dir[1] * side * lz * 0.26
                    ry = y - ly * 0.22
                    m.tube([(rx, ry, rz), (rx, ry - 0.2, rz)], [0.05, 0.006], "bone", 5)
    if lod == 0:
        side_dir = (-fwd[1], fwd[0])
        for side in (-1, 1):
            ex_ = x + fwd[0] * lx * -0.12 + side_dir[0] * side * lz * 0.44
            ez_ = z + fwd[1] * lx * -0.12 + side_dir[1] * side * lz * 0.44
            m.box((ex_, y + ly * 0.2, ez_), (0.16, 0.1, 0.08), "shadow", yaw_of(fwd))
    return fwd


def statue_rex(lod):
    m = Mason(lod)
    top = 2.2
    plinth(m, 0.0, 0.0, 6.4, 3.2, top, 0.0, lod)
    s = _sides(lod, 12)
    body = [(-4.4, top + 2.4, 0.35), (-3.1, top + 2.9, 0.2), (-1.6, top + 3.3, 0.0), (-0.3, top + 3.5, 0.0),
            (1.1, top + 3.8, 0.0), (2.0, top + 4.5, 0.12), (2.5, top + 5.2, 0.3)]
    radii = [0.08, 0.38, 0.75, 1.0, 1.05, 0.78, 0.6]
    if lod >= 2:
        body, radii = body[1:], radii[1:]
    m.tube(*_spline(body, radii, lod), STONE, s, squash=1.25)
    # Tail rest: carved stump carrying the tail like the sculptors' own support.
    m.box((-3.0, top + 1.2, 0.2), (0.7, 2.4, 0.7), "basalt", taper=0.7)
    for side in (-1, 1):
        z = side * 0.6
        _limb(m, [(-0.3, top + 3.2, z), (0.5, top + 1.9, z * 1.05), (-0.15, top + 0.8, z), (0.35, top + 0.12, z)],
              [0.62, 0.42, 0.26, 0.2], lod)
        m.box((0.75, top + 0.12, z), (1.0, 0.24, 0.45), STONE, taper=0.8)
        if lod <= 1:
            _limb(m, [(1.4, top + 3.4, z * 0.9), (1.9, top + 2.9, z), (2.25, top + 3.05, z * 0.9)],
                  [0.16, 0.12, 0.05], lod)
    _head(m, (3.15, top + 5.65, 0.55), (1.9, 0.9, 0.82), 25.0, lod, jaw=0.5, teeth=True)
    return m


def statue_titan(lod):
    m = Mason(lod)
    top = 1.8
    plinth(m, 0.0, 0.0, 9.4, 3.6, top, 0.0, lod)
    s = _sides(lod, 12)
    # The neck leaves the shoulders in a smooth S: shoulder, base, mid and throat stations.
    body = [(-6.8, top + 0.35, 1.0), (-6.0, top + 0.9, 0.7), (-4.6, top + 1.9, 0.3), (-2.8, top + 3.0, 0.0),
            (-1.2, top + 3.4, 0.0), (1.0, top + 3.7, 0.0), (2.1, top + 4.15, 0.0), (2.8, top + 4.95, 0.05),
            (3.25, top + 6.0, 0.2), (3.6, top + 7.3, 0.33), (3.85, top + 8.4, 0.42), (3.95, top + 8.85, 0.45)]
    radii = [0.08, 0.25, 0.55, 1.05, 1.6, 1.65, 1.2, 0.8, 0.62, 0.5, 0.43, 0.38]
    if lod >= 2:
        body, radii = body[1:], radii[1:]
    m.tube(*_spline(body, radii, lod), STONE, s, squash=1.15)
    for x in (-1.3, 1.3):
        for side in (-1, 1):
            z = side * 0.85
            _limb(m, [(x, top + 3.2, z), (x + 0.1, top + 1.6, z), (x, top + 0.15, z)], [0.62, 0.55, 0.6], lod)
    _head(m, (4.3, top + 9.0, 0.6), (1.25, 0.6, 0.62), 30.0, lod)
    return m


def statue_horned(lod):
    m = Mason(lod)
    top = 1.6
    plinth(m, 0.0, 0.0, 6.8, 3.2, top, 0.0, lod)
    s = _sides(lod, 12)
    body = [(-3.7, top + 1.3, 0.3), (-2.5, top + 1.75, 0.1), (-0.9, top + 2.2, 0.0), (0.7, top + 2.15, 0.0),
            (1.7, top + 1.85, 0.0)]
    radii = [0.1, 0.5, 1.2, 1.25, 0.95]
    m.tube(*_spline(body, radii, lod), STONE, s, squash=1.05)
    for x in (-1.2, 1.0):
        for side in (-1, 1):
            z = side * 0.8
            _limb(m, [(x, top + 1.6, z), (x + 0.15, top + 0.8, z * 1.1), (x + 0.05, top + 0.12, z * 1.1)],
                  [0.48, 0.4, 0.42], lod)
    fwd = _head(m, (2.75, top + 1.75, 0.25), (1.7, 1.15, 1.05), 18.0, lod, beak=True)
    # Frill: a scalloped fan standing across the neck, its spikes in bone.
    fx, fz = 2.15, 0.2
    side_dir = (-fwd[1], fwd[0])
    count = {0: 9, 1: 7}.get(lod, 5)
    fan = _fan(count)
    m.prism(fan, (fx, top + 2.0, fz), side_dir, fwd, -0.12, 0.12, STONE)
    if lod <= 1:
        for k in range(count):
            a = radians(15 + 150 * k / max(1, count - 1))
            bx = fx + side_dir[0] * 1.5 * cos(a)
            bz = fz + side_dir[1] * 1.5 * cos(a)
            by = top + 2.0 + 1.75 * sin(a)
            tip = (bx + side_dir[0] * 0.35 * cos(a) - fwd[0] * 0.15, by + 0.4 * sin(a), bz + side_dir[1] * 0.35 * cos(a)
                   - fwd[1] * 0.15)
            m.tube([(bx, by, bz), tip], [0.11, 0.01], "bone", 5)
    # Two brow horns and a nose horn sweep forward.
    hx, hy, hz = 2.75, top + 1.75, 0.25
    for side in (-1, 1):
        root = (hx + fwd[0] * 0.1 + side_dir[0] * side * 0.35, hy + 0.5, hz + fwd[1] * 0.1 + side_dir[1] * side * 0.35)
        tip = (root[0] + fwd[0] * 1.7, root[1] + 0.9, root[2] + fwd[1] * 1.7)
        mid = ((root[0] + tip[0]) / 2, (root[1] + tip[1]) / 2 + 0.25, (root[2] + tip[2]) / 2)
        m.tube([root, mid, tip], [0.2, 0.12, 0.012], "bone", _sides(lod, 7))
    nose = (hx + fwd[0] * 0.75, hy + 0.45, hz + fwd[1] * 0.75)
    m.tube([nose, (nose[0] + fwd[0] * 0.25, nose[1] + 0.55, nose[2] + fwd[1] * 0.25)], [0.15, 0.01], "bone",
           _sides(lod, 6))
    return m


def _fan(count):
    """Frill outline: a flat base across the neck and a scalloped arc above it."""
    pts = [(-1.45, 0.0), (1.45, 0.0)]
    for k in range(count + 1):
        a = radians(200 * k / count - 10)
        r = 1.45 if k % 2 == 0 else 1.25
        pts.append((r * cos(a), max(0.12, 1.75 * sin(a) * (r / 1.45))))
    # Drop the two lowest arc points that would fold back under the base.
    return [pts[0], pts[1]] + [p for p in pts[2:] if p[1] > 0.12]
