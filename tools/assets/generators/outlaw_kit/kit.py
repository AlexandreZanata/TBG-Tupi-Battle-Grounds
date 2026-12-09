"""Outlaw kit builder and shared frontier-fort helpers on the outlaw atlas.

Same closed-shell Mason as the arena kit (game frame: x side, y up, z forward/outside),
mapped onto the outlaw atlas. Helpers build sharpened stakes, palisade runs, gable roofs,
crates, barrels and organization banners.
"""

from math import cos, pi, sin

from generators.ancestral_arena.decor import fire_bowl, tusk, yaw_of
from generators.ancestral_arena.mason import Mason

from . import atlas

X = (1.0, 0.0)
Z = (0.0, 1.0)
G = -0.4  # footings sink this far below the pivot


class OutlawMason(Mason):
    REGIONS = atlas.REGIONS
    TILES = atlas.TILE_M
    ALIASES = {"stone": "rubble", "wood": "timber", "leather": "hide", "linen": "canvas_frostcrown"}


def stake(m, x, z, height, r, lod, region="timber", lean=(0.0, 0.0), y0=G):
    """Sharpened log: a lathe shaft with a pointed tip, optionally leaning outward."""
    sides = {0: 7, 1: 5}.get(lod, 4)
    top = (x + lean[0], y0 + height, z + lean[1])
    m.tube([(x, y0, z), (x + lean[0] * 0.85, y0 + height * 0.86, z + lean[1] * 0.85), top],
           [r, r * 0.95, 0.02], region, sides)


def palisade(m, x0, x1, z, height, lod, r=0.17, region="timber", jitter=0.25, seed=0, y0=G):
    """A run of sharpened logs from x0 to x1 at depth z, heights varied by a fixed pattern."""
    step = 2 * r * (1.0 if lod == 0 else 1.5 if lod == 1 else 2.2)
    count = max(2, int(abs(x1 - x0) / step) + 1)
    for k in range(count):
        x = x0 + (x1 - x0) * k / (count - 1)
        h = height + jitter * sin(1.7 * k + seed * 2.3) * (1 if lod <= 1 else 0)
        stake(m, x, z, h, r * (1.0 if lod == 0 else 1.25 if lod == 1 else 1.6), lod, region, y0=y0)


def beam(m, a, b, r, region="timber", sides=5):
    m.tube([a, b], r, region, sides)


def gable(m, cx, cz, length, half, eave, ridge, region, thick=0.12, along="x"):
    """Gable roof slab: the ridge runs along local x (or z), eaves `half` either side."""
    poly = [(-half, eave), (0.0, ridge), (half, eave), (half, eave - thick), (0.0, ridge - thick), (-half, eave - thick)]
    if along == "x":
        m.prism(poly, (cx, 0.0, cz), Z, X, -length / 2, length / 2, region)
    else:
        m.prism(poly, (cx, 0.0, cz), X, Z, -length / 2, length / 2, region)


def crate(m, x, y, z, size, yaw=0.0, lod=0):
    m.box((x, y + size / 2, z), (size, size, size), "planks", yaw)
    if lod == 0:
        m.box((x, y + size / 2, z), (size + 0.04, size * 0.16, size + 0.04), "timber", yaw)


def barrel(m, x, z, lod=0, y0=0.0, region="planks"):
    sides = {0: 10, 1: 7}.get(lod, 5)
    m.lathe(x, z, [(y0, 0.3), (y0 + 0.45, 0.36), (y0 + 0.9, 0.3)], region, sides)
    if lod == 0:
        for y in (y0 + 0.18, y0 + 0.72):
            m.lathe(x, z, [(y - 0.03, 0.345), (y + 0.03, 0.345)], "iron", sides)


def cloth(m, top, tan, fwd, width, height, region, lod=0, torn=True):
    """Hanging cloth from a pole crossbar at `top`; a ragged hem when torn."""
    w = width / 2
    if torn and lod == 0:
        poly = [(-w, 0.1 * height), (-w * 0.5, 0.0), (-w * 0.1, 0.12 * height), (w * 0.35, 0.02 * height),
                (w, 0.14 * height), (w, height), (-w, height)]
    else:
        poly = [(-w, 0.0), (w, 0.0), (w, height), (-w, height)]
    m.prism(poly, (top[0], top[1] - height - 0.05, top[2]), tan, fwd, -0.03, 0.03, region, tile=(width, height))


def org_banner(m, x, z, org, lod, height=6.0, width=1.4, drop=3.0):
    """Organization standard: log pole, crossbar, emblem cloth and an org-specific finial."""
    sides = {0: 7, 1: 5}.get(lod, 4)
    m.box((x, (G + 0.3) / 2, z), (0.9, 0.3 - G, 0.9), "rubble", taper=0.8)
    m.lathe(x, z, [(0.3, 0.12), (height, 0.09)], "timber", sides)
    beam(m, (x - width / 2 - 0.15, height - 0.45, z), (x + width / 2 + 0.15, height - 0.45, z), 0.06, "timber", 4)
    cloth(m, (x, height - 0.45, z + 0.06), X, Z, width, drop, f"banner_{org}", lod)
    if lod >= 1:
        return
    if org == "ashclaw":
        for k in (-1, 0, 1):
            m.tube([(x + 0.08 * k, height, z), (x + 0.12 * k + 0.1, height + 0.45, z), (x + 0.12 * k + 0.25,
                                                                                         height + 0.62, z)],
                   [0.05, 0.035, 0.006], "bone", 5)
    elif org == "ironfang":
        m.tube([(x, height - 0.05, z), (x, height + 0.7, z)], [0.12, 0.006], "iron", 6)
    else:
        for k in range(5):
            a = 2 * pi * k / 5
            m.tube([(x + 0.12 * cos(a), height - 0.05, z + 0.12 * sin(a)),
                    (x + 0.18 * cos(a), height + 0.4 + 0.25 * (k % 2), z + 0.18 * sin(a))], [0.05, 0.006], "ice", 4)


def hearth_ring(m, x, z, lod, radius=0.9):
    """Stone ring with logs and an emissive fire (no light)."""
    stones = {0: 9, 1: 6}.get(lod, 5)
    for k in range(stones):
        a = 2 * pi * k / stones
        m.box((x + radius * cos(a), 0.12, z + radius * sin(a)), (0.42, 0.34, 0.32), "rubble", -a + pi / 2)
    m.lathe(x, z, [(0.0, radius * 0.8), (0.08, radius * 0.75)], "ember", 8 if lod == 0 else 6)
    if lod == 0:
        for k in range(3):
            a = 2 * pi * k / 3 + 0.4
            beam(m, (x + 0.55 * cos(a), 0.1, z + 0.55 * sin(a)), (x + 0.05 * cos(a), 0.45, z + 0.05 * sin(a)), 0.07,
                 "charred", 5)
    m.lathe(x, z, [(0.08, 0.45), (0.5, 0.3), (1.05, 0.08), (1.25, 0.0)], "fire", 7 if lod == 0 else 5)


__all__ = ["OutlawMason", "stake", "palisade", "beam", "gable", "crate", "barrel", "cloth", "org_banner",
           "hearth_ring", "fire_bowl", "tusk", "yaw_of", "X", "Z", "G"]
