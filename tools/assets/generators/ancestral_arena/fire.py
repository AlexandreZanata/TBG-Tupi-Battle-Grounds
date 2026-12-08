"""Emissive fire braziers: no light sources, the flame and ember trims glow by emission."""

from . import plan
from .decor import fire_bowl, ring_points, tusk
from .mason import Mason

G = plan.GRADE


def brazier(lod):
    """Waist-high stone pedestal bowl for podiums, booths and pavilions."""
    m = Mason(lod)
    sides = 10 if lod == 0 else 6
    m.lathe(0.0, 0.0, [(G, 0.5), (0.25, 0.48), (0.35, 0.3), (0.95, 0.24), (1.05, 0.34)], "basalt", sides)
    fire_bowl(m, 0.0, 1.05, 0.0, 0.5, lod + (1 if lod else 0))
    return m


def brazier_great(lod):
    """Monumental fire altar: stepped base, carved pedestal, bronze bowl ringed by tusks."""
    m = Mason(lod)
    m.box((0.0, (G + 0.45) / 2, 0.0), (3.4, 0.45 - G, 3.4), "basalt")
    m.box((0.0, 0.7, 0.0), (2.6, 0.5, 2.6), "ashlar")
    m.box((0.0, 1.85, 0.0), (1.6, 1.8, 1.6), "carved" if lod <= 1 else "ashlar", taper=0.85)
    m.box((0.0, 2.9, 0.0), (2.0, 0.3, 2.0), "basalt")
    sides = {0: 16, 1: 10}.get(lod, 8)
    r = 1.35
    m.lathe(0.0, 0.0, [(3.05, 0.5), (3.3, 0.9), (3.7, r * 1.05), (3.95, r * 1.1), (4.05, r * 1.05)], "bronze", sides)
    m.lathe(0.0, 0.0, [(4.0, r * 1.0), (4.1, r * 0.92)], "ember", sides)
    h = 2.4
    m.lathe(0.0, 0.0, [(4.08, r * 0.85), (4.08 + h * 0.3, r * 0.7), (4.08 + h * 0.7, r * 0.3), (4.08 + h, 0.0)],
            "fire", max(6, sides - 4))
    if lod == 0:
        for k, (x, z) in enumerate(ring_points(0.0, 0.0, 0.45, 3, 0.4)):
            m.lathe(x, z, [(4.2, 0.4), (4.2 + 0.9, 0.25), (4.2 + 1.6 + 0.2 * k, 0.0)], "fire", 5)
    if lod <= 1:
        for x, z in ring_points(0.0, 0.0, 1.15, 4, 0.785):
            out = (x / 1.15, z / 1.15)
            tusk(m, (x, 2.95, z), (x + out[0] * 0.9, 4.9, z + out[1] * 0.9), 0.25, 0.16, 0.02,
                 segments=4 if lod == 0 else 3, sides=6 if lod == 0 else 4)
    return m
