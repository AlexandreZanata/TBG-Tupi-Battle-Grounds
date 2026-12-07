"""River-basin gateway: stepped clusters of columnar basalt rising from drowned stepped ruins.

Each pylon is an organ of hexagonal columns, wet and algae-stained at the foot,
stepping up from a low carved front row to a tall core. A dressed basalt block set
into the front row carries the shared jewel seat; glyph drums run across the front
row and above the jewel. Sunken stepped courses, fallen drums, algae and rushes sit
outside the road; the veil stays clear between the clusters.
"""

import math

from . import kit

GRAIN = ("plank",)
HEIGHTS = {-1: 6.05, 1: 5.45}
APOTHEM = math.cos(math.pi / 6)
R = 0.335
# (local x away from the road, y, height below the core, row). Row 0 is the front.
COLUMNS = [
    (-0.59, -0.51, None, 0), (0.0, -0.51, None, 0), (0.59, -0.51, None, 0), (1.18, -0.51, 2.55, 0),
    (-0.295, 0.0, 0.45, 1), (0.295, 0.0, 0.0, 1), (0.885, 0.0, 0.85, 1), (1.475, 0.0, 2.15, 1),
    (-0.59, 0.51, 1.05, 2), (0.0, 0.51, 0.25, 2), (0.59, 0.51, 0.65, 2), (1.18, 0.51, 1.85, 2),
    (0.295, 1.02, 1.55, 3), (0.885, 1.02, 2.45, 3),
]


def column(m, s, cx, lx, y, top, row, zs):
    """Drums from a wet algae skirt up to a weathered, slightly tilted top."""
    x = cx + s * lx
    r = R * m.rng.uniform(0.95, 1.04)
    cuts = [-0.12, 0.78]
    if row == 0:
        cuts += [1.12, 1.50]
    z = cuts[-1]
    while z + 1.5 < top:
        z += m.rng.uniform(0.95, 1.35)
        cuts.append(z)
    cuts.append(top)
    if m.lod >= 2:
        cuts = [-0.12, top]
    lean = (s * m.rng.uniform(0.0, 0.012), m.rng.uniform(-0.008, 0.008))
    for k in range(len(cuts) - 1):
        z0, z1 = cuts[k], cuts[k + 1]
        if z1 - z0 < 0.08:
            continue
        surface = "growth" if k == 0 and m.lod <= 1 else "stone"
        if row == 0 and abs(z0 - 1.12) < 1e-6 and m.lod <= 1:
            surface = "glyph"
        last = k == len(cuts) - 2
        tilt = (m.rng.uniform(-0.12, 0.12), m.rng.uniform(-0.12, 0.12)) if last and m.lod <= 1 else (0.0, 0.0)
        kit.prism(m, "Basalt column drum", x + lean[0] * z0, y + lean[1] * z0, z0 + 0.012 * (k > 0), z1, r,
                  surface, 6, 0.0, 0.09 if last else 0.05, tilt=tilt)
    if m.lod == 0 and row in (0, 1) and top > 1.0:
        # A slick algae collar at the old water line.
        kit.prism(m, "Algae water-line collar", x, y, 0.50, 0.78 + 0.15 * m.rng.random(), r * 1.07, "moss", 6,
                  0.0, 0.0)
    if m.lod == 0 and row == 1 and top > 3.0:
        z = top - m.rng.uniform(0.9, 1.4)
        kit.prism(m, "Bronze column band", x, y, z, z + 0.09, r * 1.06, "bronze" if lx > 0.5 else "verdigris",
                  6, 0.0, 0.0)


def cluster(m, s, cx, zs):
    core = HEIGHTS[s]
    columns = COLUMNS if m.lod <= 1 else [c for c in COLUMNS if c[3] in (0, 1) or c[2] < 0.5]
    if m.lod >= 3:
        columns = [(0.0, -0.51, None, 0), (0.295, 0.0, 0.0, 1), (0.885, 0.0, 0.85, 1), (0.0, 0.51, 0.25, 2)]
    for lx, y, drop, row in columns:
        if drop is None:
            top = zs - 0.62 if abs(lx) < 0.3 else zs - 0.80
        else:
            top = core - drop + (m.rng.uniform(-0.08, 0.08) if m.lod <= 1 else 0)
        column(m, s, cx, lx, y, top, row, zs)
    # A dressed block set into the front row carries the jewel; a glyph lintel course caps it.
    m.block("Dressed basalt jewel seat", (cx, -0.34, zs - 0.02), (1.42, 0.58, 1.20), "stone", 0.08)
    kit.glyph_band(m, cx + s * 0.03, -0.30, zs + 0.74, 1.62, 0.66, 0.30)
    kit.crystal(m, cx, zs, -0.63)
    kit.vein(m, [(cx + s * 0.59, -0.825, 0.30), (cx + s * 0.59, -0.825, 1.08), (cx + s * 0.60, -0.84, 1.55),
                 (cx + s * 0.59, -0.825, zs - 0.95), (cx + s * 0.45, -0.66, zs - 0.62),
                 (cx + s * 0.22, -0.65, zs - 0.55)])


def drowned_steps(m, s, cx):
    """Courses of an older stepped quay, tilted and half sunk in silt around the cluster foot."""
    tiers = [(-0.16, 0.12, 3.05, 2.95, 0.42), (0.12, 0.36, 2.70, 2.55, 0.42), (0.36, 0.56, 2.30, 2.15, 0.45)]
    for k, (z0, z1, w, d, off) in enumerate(tiers if m.lod <= 1 else tiers[:2] if m.lod == 2 else tiers[:1]):
        pieces = 3 if m.lod <= 1 else 1
        for i in range(pieces):
            span = w / pieces
            lx = off - w / 2 + span * (i + 0.5)
            tilt = m.rng.uniform(-0.03, 0.03)
            m.block("Drowned stepped course", (cx + s * lx, m.rng.uniform(-0.05, 0.05), (z0 + z1) / 2 + tilt),
                    (span - 0.05, d, z1 - z0), "growth", 0.10, s * m.rng.uniform(-0.04, 0.04))
    if m.lod == 0:
        for lx, y, z in ((1.55, -1.30, 0.13), (0.6, 1.15, 0.37), (-0.35, -1.32, 0.13), (1.6, -1.08, 0.37)):
            m.block("Algae mat", (cx + s * lx, y, z), (m.rng.uniform(0.6, 0.9), 0.45, 0.05), "moss", 0.3,
                    m.rng.uniform(-0.5, 0.5))


def fallen(m, s, cx):
    if m.lod >= 3:
        return
    drums = [((1.60, -1.25, 0.42), (2.05, -0.55, 0.40)), ((1.85, 0.85, 0.30), (1.95, 1.50, 0.27))]
    for a, b in drums[: m.pick(2, 2, 1)]:
        kit.loft(m, "Fallen column drum", [(cx + s * a[0], a[1], a[2]), (cx + s * b[0], b[1], b[2])],
                 [0.31, 0.31], "stone", 6)
    if m.lod <= 1:
        spots = [(1.3, -1.25), (1.6, 0.2), (0.25, -1.30), (-0.3, 1.25), (1.35, 1.2)]
        for lx, y in spots[: m.pick(5, 2)]:
            kit.tuft(m, cx + s * lx, y, 0.05, m.pick(7, 4), m.rng.uniform(0.5, 0.7), "moss", 0.035, 0.18)


def post(m, x):
    kit.prism(m, "Basalt tablet post", x, -1.10, -0.10, 1.58, 0.12, "stone", 6, 0.0, 0.03)


def assemble(m):
    for s, cx, zs in kit.PYLONS:
        drowned_steps(m, s, cx)
        cluster(m, s, cx, zs)
        fallen(m, s, cx)
    kit.plaque(m, post)
    kit.paving(m, "growth")
