"""Ring towers, wall-top standards, forecourt columns and free-standing banner standards.

Ring pieces pivot at their own centre on the plan's ellipse with local +z facing out of
the coliseum. Wall-top standards keep their pivot on the ground below the outer wall
(inside the ring obstacle) and rise from the wall top at 11 m.
"""

from . import plan
from .decor import BANNERS, banner, fang, fire_bowl, ring_points, skull
from .mason import Mason

G = plan.GRADE
X = (1.0, 0.0)
Z = (0.0, 1.0)


def tower(lod):
    """Round bastion half-sunk into the outer wall: battered drum, frieze, fang crown and fire."""
    m = Mason(lod)
    r = plan.TOWER_RADIUS
    sides = {0: 16, 1: 12, 2: 10}.get(lod, 8)
    if lod >= 3:
        m.lathe(0.0, 0.0, [(G, r + 0.3), (13.4, r - 0.25)], "ashlar", sides)
    else:
        m.lathe(0.0, 0.0, [(G, r + 0.35), (1.6, r + 0.25)], "basalt", sides)
        m.lathe(0.0, 0.0, [(1.6, r), (12.4, r - 0.3)], "ashlar", sides)
        m.lathe(0.0, 0.0, [(12.4, r - 0.2), (13.4, r - 0.2)], "frieze", sides)
    m.lathe(0.0, 0.0, [(13.4, r + 0.15), (13.8, r + 0.15)], "basalt", sides)
    m.lathe(0.0, 0.0, [(13.8, r - 0.35), (15.4, r - 0.35)], "ashlar", sides)
    top = 15.4
    if lod <= 2:
        count = {0: 10, 1: 8}.get(lod, 6)
        for k, (x, z) in enumerate(ring_points(0.0, 0.0, r - 0.55, count, 0.3)):
            # Each fang faces outward from the drum.
            out = (x / (r - 0.55), z / (r - 0.55))
            tan = (out[1], -out[0])
            fang(m, (x, top, z), tan, out, 0.0, 0.9, 1.9, -0.2, 0.2, hook=0.1 if k % 2 else -0.1)
    if lod <= 1:
        m.lathe(0.0, 0.0, [(13.8, r - 0.6), (top + 0.05, r - 0.6)], "paving", sides)
        fire_bowl(m, 0.0, top, 0.0, 1.0, lod)
        for k, (x, z) in enumerate(ring_points(0.0, 0.0, r - 0.28, 4, 0.785)):
            m.box((x, 9.0, z), (0.5, 1.8, 0.5), "shadow")
    if lod <= 2:
        banner(m, (0.0, 12.2, r - 0.12), X, Z, 2.2, 5.6, BANNERS[2], lod)
    if lod == 0:
        skull(m, (0.0, 13.0, r + 0.1), X, Z, 1.0, 0)
    return m


def wall_standard(lod):
    """Banner pole socketed on the outer wall top; the banner faces in and out of the ring."""
    m = Mason(lod)
    base = plan.WALL_TOP
    m.box((0.0, base + 0.25, 0.0), (0.7, 0.5, 0.7), "basalt")
    m.lathe(0.0, 0.0, [(base + 0.5, 0.12), (base + 7.0, 0.09)], "timber", 8 if lod == 0 else 5)
    banner(m, (0.0, base + 6.3, 0.0), X, Z, 1.3, 3.0, BANNERS[1], lod)
    if lod == 0:
        skull(m, (0.0, base + 7.25, 0.0), X, Z, 0.45, 1)
    else:
        m.box((0.0, base + 7.2, 0.0), (0.4, 0.4, 0.3), "bone", taper=0.6)
    return m


def wall_brazier(lod):
    """Fire bowl on a basalt socket on the outer wall top; alternates with the standards."""
    m = Mason(lod)
    base = plan.WALL_TOP
    m.box((0.0, base + 0.3, 0.0), (0.9, 0.6, 0.9), "basalt", taper=0.8)
    fire_bowl(m, 0.0, base + 0.6, 0.0, 0.6, lod)
    return m


def column(lod):
    """Forecourt column: stepped plinth, carved drum, bone bands and a fire-crowned capital."""
    m = Mason(lod)
    sides = {0: 14, 1: 10}.get(lod, 6)
    m.box((0.0, (G + 0.7) / 2, 0.0), (2.2, 0.7 - G, 2.2), "basalt")
    m.box((0.0, 0.95, 0.0), (1.8, 0.5, 1.8), "ashlar")
    m.lathe(0.0, 0.0, [(1.2, 0.62), (2.4, 0.6)], "ashlar", sides)
    m.lathe(0.0, 0.0, [(2.4, 0.64), (3.6, 0.62)], "carved" if lod <= 1 else "ashlar", sides)
    m.lathe(0.0, 0.0, [(3.6, 0.6), (7.0, 0.5)], "ashlar", sides)
    if lod <= 1:
        for y in (2.35, 3.65):
            m.lathe(0.0, 0.0, [(y - 0.08, 0.7), (y + 0.08, 0.7)], "bone", sides)
    m.box((0.0, 7.25, 0.0), (1.5, 0.5, 1.5), "basalt", taper=1.15)
    if lod <= 1:
        fire_bowl(m, 0.0, 7.5, 0.0, 0.6, lod)
    else:
        m.lathe(0.0, 0.0, [(7.5, 0.5), (8.3, 0.0)], "fire", 5)
    return m


def banner_standard(lod):
    """Free-standing standard: stone foot, tall pole, crossbar banner and claw finial."""
    m = Mason(lod)
    m.box((0.0, (G + 0.5) / 2, 0.0), (1.2, 0.5 - G, 1.2), "basalt", taper=0.8)
    m.lathe(0.0, 0.0, [(0.5, 0.14), (8.0, 0.1)], "timber", {0: 8, 1: 6}.get(lod, 4))
    banner(m, (0.0, 7.4, 0.06), X, Z, 1.6, 4.0, BANNERS[0], lod)
    if lod <= 1:
        for side in (-1, 1):
            m.tube([(0.0, 8.0, 0.0), (side * 0.35, 8.5, 0.0), (side * 0.25, 8.95, 0.0)], [0.08, 0.05, 0.01],
                   "bronze", 5)
        m.lathe(0.0, 0.0, [(7.95, 0.16), (8.15, 0.16)], "bronze", 6)
    return m
