"""Ancient-highlands gateway: two wind-worn pale ochre monoliths with fossils weathering out of the strata.

Each slab is a stack of sandstone strata, alternately proud and scoured, leaning a
little away from the road and broken off on a raking line. Ammonites, a rib cage
on its spine and a great vertebra emerge from the rock; lichen crusts the faces.
The shared glyph friezes, bronze clamps, energy vein, jewel seat and plaque mark
the same builders as every other passage.
"""

import math

from . import kit

GRAIN = ("growth", "plank")
TOPS = {-1: 7.05, 1: 6.45}
FACE = -0.46


def strata(m, s, cx, zs, top):
    """Courses from the plinth to the raking break; returns the front face depth at each course."""
    cuts = [0.48]
    while cuts[-1] < top - 1.2:
        cuts.append(cuts[-1] + m.rng.uniform(0.75, 1.25))
    # Glyph friezes sit at the same heights on every gateway.
    bands = [(1.10, 1.45), (zs + 0.62, zs + 0.92)]
    if m.lod >= 2:
        cuts = [0.48, zs - 0.62, zs + 0.62, top - 1.0]
    if m.lod >= 3:
        cuts = [0.48, top - 1.0]
        bands = []
    for z0, z1 in zip(cuts, cuts[1:] + [top - 1.0]):
        if z1 - z0 < 0.1:
            continue
        t = (z0 + z1) / 2 / top
        w = 2.05 - 0.42 * t
        d = 0.92 - 0.14 * t
        proud = 0.03 if m.rng.random() < 0.5 else -0.025
        lean = s * 0.035 * (z0 + z1) / 2
        m.block("Wind-worn stratum", (cx + lean, m.rng.uniform(-0.02, 0.02), (z0 + z1) / 2),
                (w + proud, d + proud, z1 - z0 + 0.01), "stone", 0.16, s * m.rng.uniform(-0.02, 0.02))
    for z0, z1 in bands:
        zc = (z0 + z1) / 2
        t = zc / top
        kit.glyph_band(m, cx + s * 0.035 * zc, 0.0, zc, 2.10 - 0.42 * t, 0.98 - 0.14 * t, z1 - z0)
    # The raking break: the crown rises away from the road and is broken off on a slant.
    z0 = top - 1.0
    w, d = 1.62, 0.79
    lean = s * 0.035 * z0
    n = m.pick(10, 8, 6, 4)
    rings = [[], []]
    for i in range(n):
        a = i * math.tau / n + math.pi / n
        ux, uy = math.cos(a), math.sin(a)
        scale = 1 / max(abs(ux) / (w / 2), abs(uy) / (d / 2))
        px, py = ux * scale, uy * scale
        outer = (s * px / (w / 2) + 1) / 2
        rings[0].append((cx + lean + px, py, z0))
        rings[1].append((cx + lean + s * 0.04 + px * 0.9, py * 0.9,
                         z0 + 0.42 + 0.58 * outer + (0.05 * math.sin(5 * a) if m.lod <= 1 else 0)))
    m.rings("Raking broken crown", rings, "stone")


def ammonite(m, x, z, radius, face, turns=3.1):
    """A ribbed planispiral shell half sunk in the face."""
    steps = m.pick(44, 26, 22)
    b = math.log(radius / (radius * 0.06)) / (turns * math.tau)
    pts, radii = [], []
    for j in range(steps + 1):
        th = turns * math.tau * j / steps
        r = radius * 0.06 * math.exp(b * th)
        tube = max(r * 0.42, 0.012)
        rib = 1 + (0.13 * math.sin(th * 7) if m.lod == 0 else 0)
        pts.append((x + r * math.cos(th), face - tube * 0.25, z + r * math.sin(th)))
        radii.append(tube * rib)
    kit.loft(m, "Ammonite fossil", pts, radii, "growth", m.pick(7, 5, 4))


def ribcage(m, s, cx, top):
    """A spine of vertebrae across the upper face with ribs arcing down from it."""
    spine = [(cx + s * (-0.55 + 0.26 * k), FACE + 0.02, top - 1.75 - 0.20 * k) for k in range(6)]
    for k, (x, y, z) in enumerate(spine[: m.pick(6, 4, 0)]):
        m.block("Fossil vertebra", (x, y - 0.04, z), (0.24, 0.16, 0.21), "growth", 0.25, 0.4 + 0.1 * k)
    for k, (x, y, z) in enumerate(spine[1: 1 + m.pick(5, 3, 0)]):
        pts = []
        for j in range(m.pick(6, 4) + 1):
            t = j / m.pick(6, 4)
            a = math.pi * (0.1 + 0.75 * t)
            pts.append((x + s * (0.45 * math.sin(a) - 0.05), y - 0.04 - 0.05 * math.sin(a),
                        z - 1.05 * t + 0.25 * math.sin(math.pi * t)))
        kit.loft(m, "Fossil rib", pts, [0.07 - 0.04 * j / len(pts) for j in range(len(pts))], "growth", 6)


def vertebra(m, x, y):
    """A great dinosaur vertebra weathering out at the foot, half buried."""
    m.beam("Vertebral centrum", (x - 0.22, y, 0.18), (x + 0.20, y - 0.06, 0.22), 0.30, "growth", m.pick(10, 8, 6),
           0.27)
    kit.loft(m, "Neural spine", [(x, y - 0.02, 0.35), (x - 0.04, y, 0.75), (x - 0.10, y + 0.04, 1.08)],
             [0.11, 0.08, 0.04], "growth", 5, flat=0.45, horizontal=True)
    for side in (-1, 1):
        kit.loft(m, "Transverse process",
                 [(x, y - 0.02, 0.40), (x + side * 0.30, y - 0.04, 0.50), (x + side * 0.52, y - 0.02, 0.44)],
                 [0.07, 0.055, 0.03], "growth", 5)


def lichen(m, cx, zs, top, count):
    for k in range(count):
        for _ in range(8):
            lx = m.rng.uniform(-0.85, 0.85)
            z = m.rng.uniform(0.7, top - 1.3)
            if abs(z - zs) > 0.85 or abs(lx) > 0.75:
                break
        r = m.rng.uniform(0.12, 0.30)
        stretch = m.rng.uniform(0.45, 0.8)
        outline = [(cx + lx + r * math.cos(a) * m.rng.uniform(0.45, 1.15),
                    z + r * stretch * math.sin(a) * m.rng.uniform(0.45, 1.15))
                   for a in (i * math.tau / 9 for i in range(9))]
        t = z / top
        m.relief("Lichen crust", outline, -(0.92 - 0.14 * t) / 2 - 0.005, 0.06, "moss")


def foot(m, s, cx):
    m.block("Monolith plinth", (cx + s * 0.32, 0, 0.08), (2.85, 1.90, 0.36), "stone", 0.14, 0)
    m.block("Monolith footing", (cx + s * 0.22, 0, 0.36), (2.45, 1.45, 0.26), "glyph" if m.lod <= 1 else "stone",
            0.10, s * 0.02)
    if m.lod <= 2:
        for k, (lx, y, size) in enumerate(((1.75, -0.95, 0.55), (1.82, -0.90, 0.38), (1.77, -0.94, 0.24))):
            m.block("Cairn stone", (cx + s * lx, y, 0.12 + 0.30 * k), (size, size * 0.8, 0.28), "stone", 0.3,
                    s * 0.7 * k)
    if m.lod <= 1:
        m.block("Fallen strata slab", (cx + s * 1.75, 0.85, 0.14), (1.25, 0.70, 0.30), "stone", 0.2, s * 0.35)
        for lx, y in ((1.5, -1.25), (0.2, 1.15), (1.75, 0.0), (-0.3, -1.15))[: m.pick(4, 2)]:
            kit.tuft(m, cx + s * lx, y, 0.02, m.pick(7, 5), m.rng.uniform(0.35, 0.55), "moss", 0.03, 0.25)


def monolith(m, s, cx, zs):
    top = TOPS[s]
    foot(m, s, cx)
    strata(m, s, cx, zs, top)
    kit.crystal(m, cx, zs, FACE)
    for z in (0.62, top - 1.12) if m.lod <= 1 else (top - 1.12,):
        t = z / top
        kit.clamps(m, cx + s * 0.035 * z, 0.0, [z], 2.05 - 0.42 * t + 0.07, 0.92 - 0.14 * t + 0.07, 0.0)
    kit.vein(m, [(cx + s * 0.52, FACE - 0.02, 0.55), (cx + s * 0.52, FACE - 0.02, 1.05),
                 (cx + s * 0.54, FACE - 0.07, 1.30), (cx + s * 0.52, FACE - 0.02, zs - 0.95),
                 (cx + s * 0.42, FACE - 0.03, zs - 0.70), (cx + s * 0.20, FACE - 0.03, zs - 0.60)])
    if m.lod <= 1:
        lichen(m, cx, zs, top, m.pick(9, 5))


def post(m, x):
    m.block("Ochre tablet post", (x, -1.10, 0.74), (0.22, 0.20, 1.68), "stone", 0.2, 0.0)


def assemble(m):
    for s, cx, zs in kit.PYLONS:
        monolith(m, s, cx, zs)
    if m.lod <= 2:
        ammonite(m, 5.50 - 0.05, 4.35, 0.44, FACE)
        ammonite(m, -5.35 + 0.45, 2.05, 0.22, FACE)
        ribcage(m, -1, -5.35, TOPS[-1])
        vertebra(m, -5.35 - 1.55, -1.05)
    kit.plaque(m, post)
    kit.paving(m)
