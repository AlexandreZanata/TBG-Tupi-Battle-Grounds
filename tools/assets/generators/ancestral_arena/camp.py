"""Preparation-hall dressing: open pavilion, weapon rack, Arena Master booth and mount post.

Fronts face local +z. Timber is lashed with rope and bone; roofs are stretched hide.
"""

from . import plan
from .decor import BANNERS, banner, fire_bowl, skull, tusk
from .mason import Mason

G = plan.GRADE
X = (1.0, 0.0)
Z = (0.0, 1.0)


def _post(m, x, z, y0, y1, r, lod, region="timber"):
    m.lathe(x, z, [(y0, r * 1.1), (y1, r * 0.9)], region, {0: 8, 1: 6}.get(lod, 4))
    if lod == 0:
        m.lathe(x, z, [(y1 - 0.55, r * 1.25), (y1 - 0.35, r * 1.25)], "rope", 6)


def _gable(m, x0, x1, half, eave, ridge, region="hide", thick=0.12):
    """Gable roof along local x: a bent slab from eave to ridge on both sides of z = 0."""
    poly = [(-half, eave), (0.0, ridge), (half, eave), (half, eave - thick), (0.0, ridge - thick),
            (-half, eave - thick)]
    m.prism(poly, (0.0, 0.0, 0.0), Z, X, x0, x1, region)


def _rack(m, cx, cz, lod, spears=5):
    """A-frame rack: two trestles, a crossbar, leaning spears, clubs and a hide shield."""
    for side in (-1, 1):
        x = cx + side * 1.0
        m.tube([(x, 0.0, cz - 0.45), (x, 1.55, cz)], 0.06, "timber", 5)
        m.tube([(x, 0.0, cz + 0.45), (x, 1.55, cz)], 0.06, "timber", 5)
    m.tube([(cx - 1.15, 1.45, cz), (cx + 1.15, 1.45, cz)], 0.06, "timber", 5)
    count = spears if lod == 0 else max(2, spears - 2)
    for k in range(count):
        x = cx - 0.8 + 1.6 * k / max(1, count - 1)
        m.tube([(x, 0.0, cz - 0.42), (x, 2.3, cz + 0.12)], 0.035, "timber", 4)
        tip = (x, 2.3, cz + 0.12)
        m.tube([tip, (x, 2.62, cz + 0.2)], [0.06, 0.006], "bronze", 4)
    if lod == 0:
        for k, x in enumerate((cx - 0.5, cx + 0.45)):
            m.tube([(x, 0.0, cz + 0.4), (x + 0.05, 1.0, cz + 0.15)], [0.04, 0.06], "timber", 5)
            m.lathe(x + 0.05, cz + 0.15, [(0.95, 0.06), (1.05, 0.13), (1.2, 0.11), (1.3, 0.0)], "bone", 6)
    m.lathe(cx + 0.95, cz + 0.32, [(0.35, 0.02), (0.4, 0.5), (0.47, 0.5), (0.5, 0.05)], "hide",
            8 if lod == 0 else 6, squash=1.0)


def weapon_rack(lod):
    m = Mason(lod)
    _rack(m, 0.0, 0.0, lod)
    return m


def prep_pavilion(lod):
    """Open-fronted hide pavilion on a stone floor: six posts, plank back wall, rack, bench, banner."""
    m = Mason(lod)
    w, d = 8.0, 6.0
    m.box((0.0, (G + 0.35) / 2, 0.0), (w + 0.6, 0.35 - G, d + 0.6), "basalt")
    m.box((0.0, 0.4, 0.0), (w + 0.2, 0.1, d + 0.2), "paving")
    for x in (-w / 2 + 0.3, 0.0, w / 2 - 0.3):
        for z in (-d / 2 + 0.3, d / 2 - 0.3):
            _post(m, x, z, 0.45, 3.5, 0.17, lod)
    for z in (-d / 2 + 0.3, d / 2 - 0.3):
        m.box((0.0, 3.45, z), (w + 0.2, 0.22, 0.22), "timber")
    _gable(m, -w / 2 - 0.5, w / 2 + 0.5, d / 2 + 0.7, 3.25, 5.0)
    m.box((0.0, 4.92, 0.0), (w + 1.2, 0.2, 0.2), "timber")
    if lod <= 1:
        m.box((0.0, 1.05, -d / 2 + 0.3), (w - 0.6, 1.2, 0.12), "planks")
        _rack(m, -1.8, -d / 2 + 1.0, lod)
        _rack(m, 1.8, -d / 2 + 1.0, lod, spears=4)
        m.box((0.0, 0.72, 1.0), (2.6, 0.12, 0.5), "planks")
        for x in (-1.1, 1.1):
            m.box((x, 0.58, 1.0), (0.14, 0.26, 0.4), "timber")
        banner(m, (0.0, 4.2, d / 2 + 0.75), X, Z, 1.3, 2.4, BANNERS[0], lod)
        skull(m, (0.0, 5.05, d / 2 + 0.75), X, Z, 0.6, lod + 1)
    if lod == 0:
        for x in (-w / 2 - 0.5, w / 2 + 0.5):
            tusk(m, (x, 4.2, -d / 2 - 0.4), (x, 5.6, -d / 2 - 1.0), 0.2, 0.09, 0.01)
            tusk(m, (x, 4.2, d / 2 + 0.4), (x, 5.6, d / 2 + 1.0), 0.2, 0.09, 0.01)
    return m


def master_booth(lod):
    """Arena Master booth: stepped dais, carved counter, high seat, hide canopy and braziers."""
    m = Mason(lod)
    w, d, h = 6.0, 4.4, 0.9
    m.box((0.0, (G + h) / 2, -0.3), (w, h - G, d), "ashlar")
    m.box((0.0, h + 0.05, -0.3), (w + 0.2, 0.1, d + 0.2), "paving")
    for k in range(3):
        m.box((0.0, (G + h * (k + 1) / 4) / 2, d / 2 - 0.3 + 0.35 * (3 - k)), (2.4, h * (k + 1) / 4 - G, 0.36), "paving")
    # Counter facing the visitors, carved on its front.
    m.box((0.0, h + 0.6, 1.2), (3.6, 1.1, 0.8), "carved" if lod <= 1 else "ashlar")
    m.box((0.0, h + 1.2, 1.25), (3.9, 0.12, 1.0), "basalt")
    # High-backed stone seat of the master.
    m.box((0.0, h + 0.3, -1.4), (1.3, 0.6, 1.0), "basalt")
    m.box((0.0, h + 1.5, -1.85), (1.5, 2.4, 0.3), "basalt", taper=0.7)
    if lod <= 1:
        skull(m, (0.0, h + 2.85, -1.75), X, Z, 0.7, lod)
    for x in (-w / 2 + 0.25, w / 2 - 0.25):
        for z in (-d / 2 - 0.05, d / 2 - 0.55):
            _post(m, x, z, h + 0.1, h + 3.4, 0.16, lod)
    m.box((0.0, h + 3.45, -0.3), (w + 0.6, 0.14, d + 0.4), "hide")
    m.box((0.0, h + 3.32, d / 2 - 0.1), (w + 0.6, 0.3, 0.1), "bone" if lod <= 1 else "hide")
    if lod <= 1:
        for k, x in enumerate((-w / 2 + 0.25, w / 2 - 0.25)):
            banner(m, (x, h + 3.2, -d / 2 - 0.25), X, Z, 1.0, 2.2, BANNERS[k + 1], lod)
        skull(m, (0.0, h + 3.9, d / 2 - 0.1), X, Z, 0.8, lod + 1)
        for x in (-1.7, 1.7):
            m.lathe(x, d / 2 + 0.8, [(G, 0.32), (0.2, 0.3), (0.3, 0.2), (0.85, 0.16), (0.95, 0.24)], "basalt", 8)
            fire_bowl(m, x, 0.95, d / 2 + 0.8, 0.34, lod + 1)
    return m


def mount_post(lod):
    """Hitching post with a rope-wound crossbar and a stone water trough."""
    m = Mason(lod)
    for x in (-1.0, 1.0):
        _post(m, x, 0.0, G, 2.2, 0.14, lod)
    m.box((0.0, 1.9, 0.0), (2.6, 0.18, 0.18), "timber")
    if lod == 0:
        for x in (-0.55, 0.0, 0.55):
            m.lathe(x, 0.0, [(1.78, 0.14), (2.02, 0.14)], "rope", 6)
    m.box((0.0, (G + 0.65) / 2, 0.8), (2.2, 0.65 - G, 0.8), "ashlar")
    m.box((0.0, 0.62, 0.8), (1.9, 0.06, 0.55), "shadow")
    if lod == 0:
        skull(m, (0.0, 2.25, 0.0), X, Z, 0.45, 1)
    return m
