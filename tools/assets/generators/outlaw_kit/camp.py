"""Camp pieces: org barricades, lean-to shelter, org tents, hearth, Iron Fang forge, banners.

Fronts (doors, open sides, banner faces) look along local +z.
"""

from math import cos, pi, sin

from .kit import G, X, Z, OutlawMason, barrel, beam, cloth, crate, gable, hearth_ring, org_banner


def barricade_ashclaw(lod):
    """Cheval-de-frise: a log run through crossed, fire-hardened stakes."""
    m = OutlawMason(lod)
    m.tube([(-2.0, 0.62, 0.0), (2.0, 0.62, 0.0)], 0.19, "timber", {0: 8, 1: 5}.get(lod, 4))
    count = 5 if lod == 0 else 3
    for k in range(count):
        x = -1.7 + 3.4 * k / (count - 1)
        for side in (-1, 1):
            a = (-0.15, 0.62 - 0.55, -side * 0.55)
            b = (0.15, 0.62 + 0.75, side * 0.78)
            m.tube([(x + a[0], a[1], a[2]), (x + b[0], b[1], b[2])], [0.08, 0.012], "charred", 5 if lod == 0 else 4)
    if lod == 0:
        cloth(m, (1.9, 1.35, 0.0), Z, X, 0.5, 0.8, "banner_ashclaw", lod)
    return m


def barricade_ironfang(lod):
    """Heavy plated barricade: timber frame, overlapping rusted plates, iron fangs on top."""
    m = OutlawMason(lod)
    for x in (-1.9, 0.0, 1.9):
        m.tube([(x, G, 0.0), (x, 2.0, 0.0)], 0.13, "timber", 5)
        if lod <= 1:
            beam(m, (x, 0.0, -0.95), (x, 1.6, -0.1), 0.08, "timber", 4)
    for k, x in enumerate((-1.45, -0.05, 1.35)):
        m.box((x, 1.0, 0.18), (1.45, 1.75, 0.1), "rust", 0.04 * (k - 1))
    if lod <= 1:
        for k in range(7 if lod == 0 else 4):
            x = -1.8 + 3.6 * k / (6 if lod == 0 else 3)
            m.tube([(x, 1.85, 0.2), (x, 2.35, 0.45)], [0.07, 0.006], "iron", 4)
    return m


def barricade_frostcrown(lod):
    """Dressed frost-stone blocks in a disciplined line, crowned with ice spikes."""
    m = OutlawMason(lod)
    for k, x in enumerate((-1.4, 0.0, 1.4)):
        m.box((x, (G + 1.1) / 2, 0.0), (1.3, 1.1 - G, 0.9), "frost_stone", 0.0, taper=0.92)
        if lod == 0:
            for dx in (-0.35, 0.35):
                m.tube([(x + dx, 1.05, 0.0), (x + dx * 1.2, 1.7 + 0.2 * (k % 2), 0.05)], [0.09, 0.006], "ice", 4)
        elif lod == 1:
            m.tube([(x, 1.05, 0.0), (x, 1.8, 0.05)], [0.1, 0.01], "ice", 4)
    return m


def shelter(lod):
    """Lean-to: slanted thatch roof on four posts, a hide side flap, bedding and a crate."""
    m = OutlawMason(lod)
    for x in (-1.9, 1.9):
        beam(m, (x, G, 1.3), (x, 2.4, 1.3), 0.1, "timber", 5)
        beam(m, (x, G, -1.3), (x, 1.1, -1.3), 0.1, "timber", 5)
    poly = [(-1.6, 0.95), (1.6, 2.35), (1.6, 2.2), (-1.6, 0.8)]
    m.prism(poly, (0.0, 0.0, 0.0), Z, X, -2.15, 2.15, "thatch")
    if lod <= 1:
        poly = [(-1.4, 0.0), (1.3, 0.0), (1.3, 2.2), (-1.4, 0.95)]
        m.prism(poly, (-2.0, 0.0, 0.0), Z, X, -0.03, 0.03, "hide")
        m.box((0.4, 0.06, -0.2), (1.8, 0.12, 1.2), "hide", 0.1)
        crate(m, 1.4, 0.0, 0.6, 0.6, 0.3, lod)
    return m


def _door(m, x, z, w, h, fwd, lod):
    m.prism([(-w / 2, 0.0), (w / 2, 0.0), (0.0, h)], (x, 0.0, z), (fwd[1], -fwd[0]), fwd, 0.0, 0.05, "shadow")


def tent_ashclaw(lod):
    """Conical raider tent of soot-grey canvas with ember claw marks and crossed poles."""
    m = OutlawMason(lod)
    sides = {0: 12, 1: 8}.get(lod, 6)
    m.lathe(0.0, 0.0, [(G * 0.2, 2.2), (0.05, 2.15), (2.4, 1.0), (4.0, 0.16)], "canvas_ashclaw", sides)
    if lod <= 1:
        for k in range(5):
            a = 2 * pi * k / 5 + 0.3
            m.tube([(0.1 * cos(a), 3.6, 0.1 * sin(a)), (0.35 * cos(a), 4.7, 0.35 * sin(a))], 0.05, "timber", 4)
    _door(m, 0.0, 2.05, 1.1, 1.7, Z, lod)
    if lod == 0:
        m.box((0.0, 0.25, 2.6), (1.2, 0.04, 0.7), "hide")
    return m


def tent_ironfang(lod):
    """Rust-red ridge tent on a log frame, guyed with ropes and iron stakes."""
    m = OutlawMason(lod)
    gable(m, 0.0, 0.0, 4.4, 1.7, 0.15, 2.7, "canvas_ironfang", along="z")
    for z in (-2.2, 2.2):
        poly = [(-1.55, 0.15), (1.55, 0.15), (0.0, 2.55)]
        m.prism(poly, (0.0, 0.0, z), X, Z, -0.03, 0.03, "canvas_ironfang")
    _door(m, 0.0, 2.25, 1.0, 1.8, Z, lod)
    if lod <= 1:
        beam(m, (0.0, 2.75, -2.5), (0.0, 2.75, 2.5), 0.07, "timber", 4)
        for z in (-2.45, 2.45):
            beam(m, (0.0, G, z), (0.0, 2.8, z), 0.07, "timber", 4)
    if lod == 0:
        for side in (-1, 1):
            for z in (-1.5, 1.5):
                m.tube([(side * 1.55, 0.4, z), (side * 2.4, 0.0, z)], 0.015, "rope", 3)
                m.tube([(side * 2.4, -0.2, z), (side * 2.45, 0.3, z)], [0.04, 0.02], "iron", 4)
    return m


def tent_frostcrown(lod):
    """Square command pavilion: frost canvas walls, pyramid roof, black trim, ice-crown finial."""
    m = OutlawMason(lod)
    m.box((0.0, (G + 2.0) / 2, 0.0), (3.8, 2.0 - G, 3.8), "canvas_frostcrown")
    m.lathe(0.0, 0.0, [(1.9, 2.95), (2.05, 2.95), (3.7, 0.12)], "canvas_frostcrown", 4)
    if lod <= 1:
        m.box((0.0, 1.95, 0.0), (3.95, 0.2, 3.95), "soot")
        m.lathe(0.0, 0.0, [(3.6, 0.07), (4.4, 0.05)], "timber", 4)
    _door(m, 0.0, 1.92, 1.2, 1.8, Z, lod)
    if lod == 0:
        for k in range(5):
            a = 2 * pi * k / 5
            m.tube([(0.1 * cos(a), 4.3, 0.1 * sin(a)), (0.16 * cos(a), 4.75 + 0.2 * (k % 2), 0.16 * sin(a))],
                   [0.04, 0.005], "ice", 4)
        cloth(m, (0.0, 1.9, 2.0), X, Z, 0.9, 1.5, "banner_frostcrown", lod, torn=False)
    return m


def hearth(lod):
    """Camp hearth: stone ring, logs and fire, a spit on forked posts, log stools."""
    m = OutlawMason(lod)
    hearth_ring(m, 0.0, 0.0, lod)
    if lod <= 1:
        for x in (-1.05, 1.05):
            beam(m, (x, G, 0.0), (x, 1.2, 0.0), 0.05, "timber", 4)
        beam(m, (-1.15, 1.15, 0.0), (1.15, 1.15, 0.0), 0.03, "iron", 4)
    if lod == 0:
        for a in (0.6, 2.4, 4.2):
            m.lathe(1.6 * cos(a), 1.6 * sin(a), [(0.0, 0.22), (0.42, 0.2)], "timber", 7)
    return m


def forge(lod):
    """Iron Fang forge-camp: stone forge with glowing coals, hood, bellows, anvil, quench barrel."""
    m = OutlawMason(lod)
    for x in (-1.8, 1.8):
        for z in (-1.4, 1.4):
            beam(m, (x, G, z), (x, 2.8, z), 0.1, "timber", 5)
    gable(m, 0.0, 0.0, 4.2, 1.8, 2.55, 3.4, "hide", along="x")
    m.box((-0.8, (G + 0.9) / 2, -0.6), (1.8, 0.9 - G, 1.2), "rubble")
    m.box((-0.8, 0.93, -0.6), (1.4, 0.08, 0.85), "ember")
    m.box((-0.8, 2.0, -0.75), (1.2, 1.3, 0.8), "soot", taper=0.45)
    if lod <= 1:
        m.box((0.45, 0.6, -0.9), (0.6, 0.35, 0.8), "hide", 0.2, taper=0.6)
        m.lathe(0.9, 0.6, [(G, 0.3), (0.5, 0.26)], "timber", 7)
        m.box((0.9, 0.62, 0.6), (0.7, 0.16, 0.3), "iron")
        m.box((0.9, 0.78, 0.6), (0.85, 0.12, 0.34), "iron", taper=0.8)
        barrel(m, 1.5, -0.6, lod, region="rust")
    if lod == 0:
        m.lathe(-0.8, -0.6, [(0.97, 0.35), (1.35, 0.2), (1.6, 0.0)], "fire", 6)
        for k in range(3):
            m.tube([(-1.6 + 0.35 * k, 1.2, 1.35), (-1.6 + 0.35 * k, 2.0, 1.35)], [0.03, 0.05], "iron", 4)
    return m


def banner(org):
    def model(lod):
        m = OutlawMason(lod)
        org_banner(m, 0.0, 0.0, org, lod)
        return m

    return model
