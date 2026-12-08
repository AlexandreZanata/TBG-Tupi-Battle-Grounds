"""Quarter buildings and wreckage: depot, stable, dilapidated house, stone ruins, cart.

Pivots sit at the footprint centre; doors and open fronts face local +z.
"""

from .kit import G, X, Z, OutlawMason, barrel, beam, crate, gable


def depot(lod):
    """Plank storehouse on a rubble footing with a thatch gable roof and stacked stores."""
    m = OutlawMason(lod)
    w, d = 6.0, 4.0
    m.box((0.0, (G + 0.4) / 2, 0.0), (w + 0.3, 0.4 - G, d + 0.3), "rubble")
    m.box((0.0, 0.4 + 1.4, 0.0), (w, 2.8, d), "planks")
    for x in (-w / 2, w / 2):
        for z in (-d / 2, d / 2):
            beam(m, (x, 0.3, z), (x, 3.25, z), 0.14, "timber", {0: 6, 1: 5}.get(lod, 4))
    poly = [(-d / 2, 3.2), (d / 2, 3.2), (0.0, 4.7)]
    for x in (-w / 2, w / 2):
        m.prism(poly, (x, 0.0, 0.0), Z, X, -0.06, 0.06, "planks")
    gable(m, 0.0, 0.0, w + 0.7, d / 2 + 0.55, 2.9, 4.85, "thatch")
    m.box((0.0, 1.45, d / 2 + 0.02), (1.6, 2.1, 0.06), "shadow")
    if lod <= 1:
        m.box((0.0, 2.6, d / 2 + 0.06), (2.0, 0.16, 0.12), "timber")
        crate(m, -2.2, 0.0, d / 2 + 0.6, 0.8, 0.2, lod)
        crate(m, -2.2, 0.8, d / 2 + 0.6, 0.6, 0.6, lod)
        barrel(m, 2.0, d / 2 + 0.6, lod)
        barrel(m, 2.65, d / 2 + 0.45, lod)
    return m


def stable(lod):
    """Open-fronted mount stable: plank back and sides, stall dividers, trough and hay."""
    m = OutlawMason(lod)
    w, d = 8.0, 5.0
    if lod <= 1:
        m.box((0.0, -0.07, 0.0), (w + 0.2, 0.2, d + 0.2), "dirt")
    m.box((0.0, 1.5, -d / 2), (w, 3.0, 0.16), "planks")
    for x in (-w / 2, w / 2):
        m.box((x, 1.3, 0.0), (0.16, 2.6, d), "planks")
    for x in (-w / 2, -w / 6, w / 6, w / 2):
        beam(m, (x, G, d / 2), (x, 3.0, d / 2), 0.15, "timber", {0: 6, 1: 5}.get(lod, 4))
    beam(m, (-w / 2 - 0.2, 3.0, d / 2), (w / 2 + 0.2, 3.0, d / 2), 0.13, "timber", 5)
    poly = [(-d / 2 - 0.6, 2.75), (d / 2 + 0.7, 3.4), (d / 2 + 0.7, 3.25), (-d / 2 - 0.6, 2.6)]
    m.prism(poly, (0.0, 0.0, 0.0), Z, X, -w / 2 - 0.4, w / 2 + 0.4, "thatch")
    if lod <= 1:
        for x in (-w / 6, w / 6):
            m.box((x, 0.75, -0.6), (0.12, 1.5, 3.4), "planks")
        m.box((0.0, 0.35, -d / 2 + 0.45), (w - 0.6, 0.6, 0.6), "timber")
        m.box((0.0, 0.62, -d / 2 + 0.45), (w - 0.9, 0.04, 0.4), "shadow")
        for x in (-2.9, 2.9):
            m.box((x, 0.45, -1.2), (1.1, 0.9, 0.6), "thatch", 0.3)
    return m


def ruined_house(lod):
    """Dilapidated daub house: broken walls with ragged tops, a fallen roof frame, rubble."""
    m = OutlawMason(lod)
    w, d = 6.0, 5.0
    m.box((0.0, (G + 0.3) / 2, 0.0), (w + 0.3, 0.3 - G, d + 0.3), "rubble")

    def broken(x0, x1, z, along, heights, region="daub"):
        steps = len(heights) - 1
        poly = [(x0, 0.3), (x1, 0.3)]
        for k in reversed(range(steps + 1)):
            poly.append((x0 + (x1 - x0) * k / steps, heights[k]))
        u, n = (X, Z) if along == "x" else (Z, X)
        origin = (0.0, 0.0, z) if along == "x" else (z, 0.0, 0.0)
        m.prism(poly, origin, u, n, -0.22, 0.22, region)

    broken(-w / 2, -0.7, d / 2, "x", [3.0, 3.1, 2.4, 2.6, 1.7])
    broken(0.7, w / 2, d / 2, "x", [1.2, 2.2, 2.8, 3.0, 3.1])
    broken(-w / 2, w / 2, -d / 2, "x", [3.1, 3.0, 2.2, 1.4, 2.0, 2.9, 3.0])
    broken(-d / 2, d / 2, -w / 2, "z", [3.0, 2.5, 3.1, 2.8])
    broken(-d / 2, 0.8, w / 2, "z", [3.0, 2.0, 1.1])
    if lod <= 1:
        beam(m, (-w / 2 + 0.3, 3.0, 0.0), (w / 2 - 0.5, 1.0, 0.3), 0.14, "charred", 5)
        beam(m, (-1.0, 3.05, -d / 2 + 0.3), (-0.6, 0.3, 1.2), 0.11, "charred", 5)
        beam(m, (1.4, 2.9, -d / 2 + 0.2), (2.2, 0.3, 0.9), 0.11, "charred", 5)
        for x, z, s in ((2.6, 1.6, 0.5), (2.2, 2.2, 0.35), (-2.4, 1.2, 0.4)):
            m.box((x, 0.3 + s / 2, z), (s * 1.4, s, s), "rubble", x)
        m.box((-1.6, 1.0 + 0.3, 0.6), (1.6, 0.08, 1.2), "thatch", 0.4)
    return m


def ruins(lod):
    """Older stone ruins: an L of broken rubble walls, two broken columns and fallen blocks."""
    m = OutlawMason(lod)

    def stepped(x0, x1, z, heights, along="x", t=0.5):
        steps = len(heights) - 1
        poly = [(x0, G), (x1, G)]
        for k in reversed(range(steps + 1)):
            poly.append((x0 + (x1 - x0) * k / steps, heights[k]))
        u, n = (X, Z) if along == "x" else (Z, X)
        origin = (0.0, 0.0, z) if along == "x" else (z, 0.0, 0.0)
        m.prism(poly, origin, u, n, -t, t, "rubble")

    stepped(-3.3, 1.5, -2.2, [2.6, 2.9, 2.2, 1.4, 1.6, 0.7])
    stepped(-2.2, 1.8, -3.3, [2.9, 2.4, 1.2, 0.6], along="z")
    sides = {0: 10, 1: 7}.get(lod, 5)
    for x, z, h in ((1.6, 1.2, 3.2), (2.9, -0.6, 1.5)):
        m.lathe(x, z, [(G, 0.5), (0.3, 0.45), (0.35, 0.36), (h, 0.32)], "rubble", sides)
    if lod <= 1:
        m.tube([(-0.6, 0.35, 1.6), (1.0, 0.33, 2.3)], 0.32, "rubble", sides)
        for x, z, s, yaw in ((-1.6, 0.5, 0.7, 0.3), (0.3, -0.4, 0.5, 1.1), (-2.6, 1.8, 0.45, 2.0)):
            m.box((x, s / 2 - 0.05, z), (s * 1.3, s, s), "rubble", yaw)
    return m


def cart(lod):
    """Abandoned wagon tipped on a broken wheel, its tongue in the dirt, sacks spilled."""
    m = OutlawMason(lod)
    m.box((0.0, 0.85, 0.0), (3.2, 0.14, 1.6), "planks")
    for z in (-0.78, 0.78):
        m.box((0.0, 1.15, z), (3.2, 0.5, 0.08), "planks")
    m.box((-1.58, 1.15, 0.0), (0.08, 0.5, 1.6), "planks")
    sides = {0: 12, 1: 8}.get(lod, 6)
    for x, z in ((-1.0, 0.9), (1.0, 0.9), (-1.0, -0.9)):
        m.tube([(x, 0.6, z - 0.06), (x, 0.6, z + 0.06)], 0.58, "timber", sides)
    # The broken wheel lies flat beside the cart.
    m.lathe(1.2, -1.6, [(0.0, 0.56), (0.12, 0.56)], "timber", sides)
    m.tube([(1.6, 0.55, 0.0), (3.4, 0.05, 0.0)], 0.07, "timber", 4)
    if lod == 0:
        for x, z in ((0.0, 0.25), (-0.7, -0.3)):
            m.lathe(x, z, [(0.92, 0.28), (1.2, 0.3), (1.4, 0.12)], "hide", 7)
        barrel(m, 0.8, -0.2, lod, y0=0.92)
    return m
