"""Shared Grand Frontier Ranch pieces (ADR-0051): palisades, viewing rails, lights, troughs, bones.

Every piece starts slightly below grade so the gently relieved city ground never shows a gap,
and each picks a cheaper construction at the far detail level instead of losing its silhouette.
"""

from math import cos, pi, sin

from mathutils import Euler

GRADE = -0.15


def stations(a, c, spacing):
    """Evenly spaced centres strictly inside the run a→c, each with its run fraction."""
    dx, dy = c[0] - a[0], c[1] - a[1]
    length = (dx * dx + dy * dy) ** 0.5
    count = max(1, round(length / spacing))
    return [(a[0] + dx * (i + 0.5) / count, a[1] + dy * (i + 0.5) / count, (i + 0.5) / count) for i in range(count)]


def ends(a, c, spacing):
    """Stations including both ends of the run, as fence posts stand."""
    dx, dy = c[0] - a[0], c[1] - a[1]
    count = max(1, round((dx * dx + dy * dy) ** 0.5 / spacing))
    return [(a[0] + dx * i / count, a[1] + dy * i / count) for i in range(count + 1)]


def inward(a, c, inner):
    """Unit offset from the run toward its `inner` side (+1 left of a→c, -1 right)."""
    dx, dy = c[0] - a[0], c[1] - a[1]
    length = max((dx * dx + dy * dy) ** 0.5, 1e-6)
    return -dy / length * inner, dx / length * inner


def _rise(height):
    return height if callable(height) else (lambda t: height)


def palisade(b, a, c, height, radius=0.19, inner=1, tip=0.38, lashed=True):
    """Sharpened log wall along a→c; `height` is metres or a function of the run fraction."""
    rise = _rise(height)
    if not b.middle:
        panel(b, a, c, rise, radius)
        return
    r = radius if b.close else radius * 1.15
    for i, (x, y, t) in enumerate(stations(a, c, 2 * r * 0.98)):
        h = rise(t) * (0.95 + 0.09 * b.rng.random())
        b.turned(x, y, GRADE, [(0, r), (h - GRADE - tip, r * 0.95), (h - GRADE, r * 0.14)], "timber", 7)
        if lashed and b.close and i % 3 == 1:
            b.turned(x, y, h * 0.6, [(0, r * 1.07), (0.07, r * 1.07)], "rope", 7)
    nx, ny = inward(a, c, inner)
    off = r + 0.06
    ax, ay, cx, cy = a[0] + nx * off, a[1] + ny * off, c[0] + nx * off, c[1] + ny * off
    b.beam((ax, ay, 0.8), (cx, cy, 0.8), 0.07)
    top = [(ax + (cx - ax) * t, ay + (cy - ay) * t, max(0.9, 0.7 * rise(t))) for t in (0, 0.25, 0.5, 0.75, 1)]
    b.path(top, 0.065, "timber")


def panel(b, a, c, rise, thickness):
    """Far-detail palisade: one extruded wall with a sawtooth crest, axis-aligned runs only."""
    along_x = abs(c[0] - a[0]) >= abs(c[1] - a[1])
    sa, sc = (a[0], c[0]) if along_x else (a[1], c[1])
    lo, hi = min(sa, sc), max(sa, sc)
    teeth = max(2, round((hi - lo) / 0.8))

    def frac(s):
        return (s - sa) / (sc - sa) if sc != sa else 0.0

    crest = []
    for k in range(teeth, -1, -1):
        s = lo + (hi - lo) * k / teeth
        crest.append((s, rise(frac(s))))
        if k:
            m = s - (hi - lo) * 0.5 / teeth
            crest.append((m, rise(frac(m)) - 0.32))
    points = [(lo, GRADE), (hi, GRADE)] + crest
    if along_x:
        b.prism(points, a[1] - thickness, a[1] + thickness, "timber")
    else:
        b.prism_x(points, a[0] - thickness, a[0] + thickness, "timber")


def rails(b, a, c, height=1.2, bars=(0.5, 1.1), spacing=2.3, gap=None, radius=0.055, skip=()):
    """Low post-and-rail viewing fence; `gap` = (fraction, width) leaves a keeper's opening and
    posts within 0.35 m of a `skip` point give way to the lamp post standing there."""
    posts = ends(a, c, spacing)
    sides = 7 if b.close else 5
    dx, dy = c[0] - a[0], c[1] - a[1]
    length = max((dx * dx + dy * dy) ** 0.5, 1e-6)
    if gap:
        g0, g1 = gap[0] - gap[1] / 2 / length, gap[0] + gap[1] / 2 / length
    for i, (x, y) in enumerate(posts):
        if all((x - sx) ** 2 + (y - sy) ** 2 > 0.35 ** 2 for sx, sy in skip):
            b.post((x, y, GRADE), (x, y, height + 0.08), 0.1, 0.085, "timber", sides=sides, segments=1)
            if b.close:
                b.turned(x, y, height - 0.14, [(0, 0.103), (0.06, 0.103)], "rope", 7)
        if i == 0:
            continue
        px, py = posts[i - 1]
        t0, t1 = (i - 1) / (len(posts) - 1), i / (len(posts) - 1)
        if gap and t0 < g1 and t1 > g0:
            continue
        for z in bars if b.middle else bars[-1:]:
            b.beam((px, py, z), (x, y, z), radius)


def keeper_gate(b, x, y, width=1.6, along_x=True, hung=True):
    """Two tall jambs, a lintel and a plank leaf, or the leaf leaning beside it when unhung."""
    ux, uy = (1, 0) if along_x else (0, 1)
    for s in (-1, 1):
        jx, jy = x + ux * s * width / 2, y + uy * s * width / 2
        b.post((jx, jy, GRADE), (jx, jy, 1.95), 0.12, 0.1, "timber", sides=7 if b.close else 5, segments=1)
    b.beam((x - ux * (width / 2 + 0.2), y - uy * (width / 2 + 0.2), 1.92),
           (x + ux * (width / 2 + 0.2), y + uy * (width / 2 + 0.2), 1.92), 0.08)
    size = (width - 0.18, 0.07, 1.15) if along_x else (0.07, width - 0.18, 1.15)
    if hung:
        b.box((x, y, 0.72), size, "planks")
        if b.middle:
            brace = (width - 0.2, 0.1, 0.08) if along_x else (0.1, width - 0.2, 0.08)
            b.box((x, y, 0.72), brace, "timber", rot=Euler((0, -0.55, 0) if along_x else (0.55, 0, 0)))
    else:
        # The leaf waits against the fence, its hinges not yet hung.
        lean = Euler((0.22, 0, 0) if along_x else (0, -0.22, 0))
        b.box((x + uy * 0.35 + ux * 1.4, y + ux * 0.35 + uy * 1.4, 0.6), size, "planks", rot=lean)


def lamp_post(b, x, y, height=2.5, toward=(0.0, -1.0)):
    """A pole with a bracket arm and a hanging amber lantern over the visitor walk."""
    b.post((x, y, GRADE), (x, y, height), 0.1, 0.08, "timber", sides=7 if b.close else 5, segments=1)
    ax, ay = x + toward[0] * 0.45, y + toward[1] * 0.45
    b.beam((x, y, height - 0.15), (ax, ay, height - 0.15), 0.045)
    if b.middle:
        b.lantern(ax, ay, height - 0.7)
    else:
        b.turned(ax, ay, height - 0.62, [(0, 0.11), (0.3, 0.11)], "amber", 5)


def trough(b, x, y, length, fill="bluepot", along_x=True):
    """A plank trough on stone feet, brimming with water or fodder."""
    size = (length, 0.55, 0.42) if along_x else (0.55, length, 0.42)
    b.box((x, y, 0.2), size, "planks", taper_top=1.08)
    inner = (length - 0.16, 0.42, 0.04) if along_x else (0.42, length - 0.16, 0.04)
    b.box((x, y, 0.4), inner, fill)
    if b.close:
        for s in (-0.4, 0.4):
            fx, fy = (x + s * length, y) if along_x else (x, y + s * length)
            b.stone_block((fx, fy, 0.02), (0.36, 0.36, 0.2), b.rng)


def _local(x, y, z, yaw):
    c, s = cos(yaw), sin(yaw)
    return lambda lx, ly, lz: (x + lx * c - ly * s, y + lx * s + ly * c, z + lz)


def skull(b, x, y, z, size=1.0, yaw=0.0, kind="theropod"):
    """A weathered skull looking toward local -Y: cranium, snout, jaw, sockets and horns."""
    at, rot, s = _local(x, y, z, yaw), Euler((0, 0, yaw)), size
    long = 1.35 if kind == "raptor" else 1.0
    b.box(at(0, 0.2 * s, 0.05 * s), (0.44 * s, 0.46 * s, 0.38 * s), "bone", rot=rot, taper_top=0.8)
    b.box(at(0, -0.32 * s * long, 0), (0.27 * s, 0.62 * s * long, 0.22 * s), "bone", rot=rot, taper_top=0.74)
    b.box(at(0, -0.14 * s * long, -0.21 * s), (0.31 * s, 0.78 * s * long, 0.07 * s), "bone", rot=rot)
    for side in (-1, 1):
        b.box(at(side * 0.21 * s, 0.12 * s, 0.11 * s), (0.05 * s, 0.15 * s, 0.12 * s), "pitch", rot=rot)
        if b.middle:
            b.box(at(side * 0.13 * s, -0.3 * s * long, 0.02 * s), (0.05 * s, 0.2 * s, 0.08 * s), "pitch", rot=rot)
        if kind == "horned":
            b.post(at(side * 0.16 * s, 0.14 * s, 0.22 * s), at(side * 0.36 * s, 0.08 * s, 0.5 * s),
                   0.07 * s, 0.012, "bone", sides=6 if b.close else 5, segments=2, crook=0.04 * s, rng=b.rng)
    if kind == "frill":
        b.prism([(x - 0.55 * s, z), (x - 0.42 * s, z + 0.45 * s), (x, z + 0.62 * s), (x + 0.42 * s, z + 0.45 * s),
                 (x + 0.55 * s, z), (x, z + 0.1 * s)], y + 0.4 * s, y + 0.48 * s, "bone", rot=rot, pivot=(x, y, z))
        for side in (-1, 1):
            b.post(at(side * 0.14 * s, 0.05 * s, 0.2 * s), at(side * 0.22 * s, -0.42 * s, 0.55 * s),
                   0.06 * s, 0.01, "bone", sides=6 if b.close else 5, segments=2)
        b.post(at(0, -0.55 * s, 0.08 * s), at(0, -0.72 * s, 0.32 * s), 0.05 * s, 0.01, "bone", sides=5, segments=1)
    if b.close:
        for i in range(5):
            for side in (-1, 1):
                b.box(at(side * 0.12 * s, (-0.6 + i * 0.1) * s * long, -0.13 * s), (0.025 * s, 0.03 * s, 0.07 * s),
                      "bone", rot=rot, taper_top=0.3)


def ribcage(b, x, y, z, length, radius, yaw=0.0, pairs=5):
    """A spine with paired curved ribs, as hung from a carcass frame or laid as a trophy."""
    at = _local(x, y, z, yaw)
    b.beam(at(0, -length / 2, 0), at(0, length / 2, 0), 0.05 * radius / 0.5 + 0.02, "bone")
    count = pairs if b.middle else max(2, pairs - 2)
    for i in range(count):
        ly = -length / 2 + length * (i + 0.5) / count
        r = radius * (0.7 + 0.3 * sin(pi * (i + 0.5) / count))
        for side in (-1, 1):
            b.path([at(0, ly, 0), at(side * r * 0.75, ly + 0.04, -r * 0.35), at(side * r * 0.82, ly + 0.08, -r * 0.95),
                    at(side * r * 0.35, ly + 0.1, -r * 1.35)], [0.035, 0.032, 0.026, 0.016], "bone")


def bedding(b, x, y, rx, ry, material="thatch"):
    """A low, loose heap of straw or sand worked into the ground."""
    sides = 10 if rx < 1.5 else 18
    b.turned(x, y, -0.04, [(0, rx), (0.08, rx * 0.88), (0.12, rx * 0.45)], material, sides, squash=ry / rx)


def snag(b, x, y, height):
    """A dead tree set in the ground as a perch: a leaning trunk with stubby forks."""
    top = (x + 0.35, y - 0.2, height)
    b.post((x, y, GRADE), top, 0.24, 0.1, "timber", sides=8 if b.close else 6, segments=3, crook=0.12, rng=b.rng)
    forks = ((0.62, 0.9, -0.5, 0.55), (0.78, -0.8, 0.3, 0.6), (0.45, 0.5, 0.75, 0.5))
    for t, dx, dy, dz in forks if b.middle else forks[:2]:
        base = (x + 0.35 * t, y - 0.2 * t, GRADE + (height - GRADE) * t)
        b.post(base, (base[0] + dx, base[1] + dy, base[2] + dz), 0.09, 0.035, "timber",
               sides=6 if b.close else 5, segments=2, crook=0.05, rng=b.rng)


def boulders(b, x, y, count, size, spread=0.8):
    for i in range(count):
        a = 2.4 * i + 0.5
        r = spread * (0.0 if i == 0 else 0.55 + 0.2 * (i % 3))
        k = size * (1.0 if i == 0 else 0.55 + 0.25 * b.rng.random())
        b.stone_block((x + r * cos(a), y + r * sin(a), k * 0.32), (k * 1.25, k, k * 0.85), b.rng)


def fern_bed(b, x, y, clumps, spread=0.9):
    count = clumps if b.middle else max(1, clumps // 2)
    for i in range(count):
        a = 2.1 * i + 0.3
        r = 0.0 if i == 0 else spread * (0.6 + 0.25 * (i % 2))
        b.foliage(x + r * cos(a), y + r * sin(a), 0.0, 0.9 + 0.25 * ((i * 7) % 3) / 2)


def shelter(b, x, y, w, d, front, back, roof=("thatch", "thatch")):
    """A pole shelter: four posts, two plates and a sewn roof falling toward the front (-Y)."""
    sides = 7 if b.close else 5
    for sy, h in ((-1, front), (1, back)):
        for sx in (-1, 1):
            px, py = x + sx * w / 2, y + sy * d / 2
            b.post((px, py, GRADE), (px, py, h), 0.12, 0.1, "timber", sides=sides, segments=1)
        b.beam((x - w / 2 - 0.18, y + sy * d / 2, h - 0.06), (x + w / 2 + 0.18, y + sy * d / 2, h - 0.06), 0.09)
    b.canopy(x, y, w + 0.6, d + 0.7, (front + back) / 2 - 0.02, 0.16, list(roof), angle=back - front, dip=0.06)


def meat_post(b, x, y, height=2.1, toward=(0.0, -1.0)):
    """A post with an arm and a hunk of meat on a rope, set for a predator's feeding."""
    b.post((x, y, GRADE), (x, y, height), 0.09, 0.075, "timber", sides=6 if b.close else 5, segments=1)
    hx, hy = x + toward[0] * 0.5, y + toward[1] * 0.5
    b.beam((x, y, height - 0.1), (hx, hy, height - 0.1), 0.04)
    b.beam((hx, hy, height - 0.12), (hx, hy, height - 0.5), 0.014, "rope")
    b.turned(hx, hy, height - 1.0, [(0, 0.05), (0.14, 0.17), (0.38, 0.15), (0.5, 0.04)], "madder", 8, squash=0.75)
    if b.middle:
        b.beam((hx, hy, height - 0.62), (hx + 0.05, hy, height - 0.32), 0.03, "bone")


def sheaf(b, x, y, h=1.0, material="thatch"):
    """A bound sheaf of fodder or fern fronds standing on its cut ends."""
    b.turned(x, y, -0.02, [(0, 0.24), (0.4 * h, 0.13), (0.62 * h, 0.16), (h, 0.25), (h + 0.06, 0.05)], material, 9)
    if b.middle:
        b.turned(x, y, 0.38 * h, [(0, 0.14), (0.06, 0.14)], "rope", 9)


def pool(b, x, y, rx, ry, rim=True):
    """A shallow water hole with a ring of set stones."""
    b.turned(x, y, -0.05, [(0, rx), (0.09, rx * 0.97)], "bluepot", 12, squash=ry / rx)
    if not (rim and b.middle):
        return
    count = 9 if b.close else 6
    for i in range(count):
        a = 6.2832 * i / count
        b.stone_block((x + rx * 1.02 * cos(a), y + ry * 1.02 * sin(a), 0.06), (0.42, 0.34, 0.24), b.rng)
