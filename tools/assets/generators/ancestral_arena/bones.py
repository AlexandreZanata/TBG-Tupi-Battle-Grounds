"""Bone monuments of the forecourt: the rib arch over the approach and horned skull trophies.

The rib arch is two mirrored halves, each pivoting on its own footing; the halves meet
over the centre 4 m from either footing (an 8 m span). The crown skull belongs to the
unmirrored half.
"""

from . import plan
from .decor import skull, tusk
from .mason import Mason

G = plan.GRADE
X = (1.0, 0.0)
Z = (0.0, 1.0)
SPAN = 8.0


def bone_arch(mirror):
    """Half rib arch: a footing and its ribs rising to the crown at local x = SPAN / 2."""

    def model(lod):
        m = Mason(lod, mirror=mirror)
        m.box((0.0, (G + 0.8) / 2, 0.0), (1.4, 0.8 - G, 1.4), "basalt", taper=0.85)
        seg = {0: 7, 1: 5}.get(lod, 3)
        sides = {0: 9, 1: 6}.get(lod, 4)
        # A great rib and, behind it, a thinner one; both meet their mirrors over the centre.
        for z, r in ((0.0, 0.42), (-1.2, 0.26)):
            if z and lod >= 2:
                continue
            tusk(m, (0.2, 0.75, z), (SPAN / 2 + 0.1, 8.2 + z * 0.4, z), 1.9, r, r * 0.35, segments=seg, sides=sides)
        if not mirror:
            skull(m, (SPAN / 2, 8.6, 0.25), X, Z, 1.5, lod)
            if lod <= 1:
                for k in range(5 if lod == 0 else 3):
                    y = 7.4 - k * 0.55
                    m.lathe(SPAN / 2, -0.1, [(y - 0.18, 0.12), (y - 0.1, 0.26), (y + 0.1, 0.26), (y + 0.18, 0.12)],
                            "bone", 7 if lod == 0 else 5)
                m.lathe(SPAN / 2, 0.0, [(8.0, 0.5), (8.35, 0.55), (8.7, 0.5)], "rope", 8)
        return m

    return model


def skull_trophy(lod):
    m = Mason(lod)
    m.box((0.0, (G + 1.1) / 2, 0.0), (1.5, 1.1 - G, 1.5), "basalt", taper=0.85)
    m.box((0.0, 1.2, 0.0), (1.7, 0.2, 1.7), "ashlar")
    if lod == 0:
        for side in (-1, 1):
            tusk(m, (side * 0.5, 1.3, -0.35), (-side * 0.75, 3.1, -0.45), 0.25, 0.12, 0.015)
    skull(m, (0.0, 1.95, 0.05), X, Z, 1.3, lod)
    return m
