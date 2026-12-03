"""Build the Outpost vault counter, its brass-bound coffer and embossed lock sign."""

from math import cos, pi, sin
from random import Random

from .builder import OutpostBuilder
from . import city_fittings


def mesh(seed):
    b = OutpostBuilder()
    rng = Random(seed)
    # Raised stone foundation, timber floor and shoulder-high service counter.
    for row in range(2):
        for col in range(6):
            b.stone_block(((col - 2.5) * 0.94, (row - 0.5) * 1.68, 0.18),
                          (0.93, 1.64, 0.37), rng)
    for i in range(11):
        b.box(((i - 5) * .51, 0, .43), (.49, 3.36, .16), "planks")
    for x in (-2.42, 2.42):
        for y in (-1.35, 1.35):
            b.post((x, y, .42), (x, y, 3.48), .19, .15, "timber", rng=rng)
            b.rope_wrap((x, y, 2.72), (0., 0., 1.), .17, .12, 3, .034)
        b.box((x, 0, 1.12), (.12, 2.7, 1.12), "planks")
    b.box((0, -1.36, 1.46), (4.9, .14, 1.96), "planks")
    b.box((0, 1.26, .94), (4.96, .22, .92), "timber")
    b.box((0, 1.26, 1.45), (5.05, .65, .14), "planks")
    for x in (-1.9, -.82, .82, 1.9):
        b.box((x, 1.40, 1.00), (.075, .12, .83), "iron")
    # Arched coffer lid and iron straps use the same silhouette around the barrel.
    profile = [(-.57, 1.03), (.57, 1.03)] + [
        (.57*cos(i*pi/8), 1.05+.42*sin(i*pi/8)) for i in range(9)]
    b.box((-.20, -.02, .90), (2.24, 1.15, .77), "planks")
    b.prism_x(profile, -1.34, .94, "planks")
    for x in (-1.08, .02, .69):
        b.box((x, .57, 1.00), (.13, .08, .68), "iron")
        b.prism_x([(y*1.04,z+.035) for y,z in profile], x-.075, x+.075, "iron")
    # Hoisted pitched canvas roof and a bronze lock silhouette on a dark sign.
    b.prism_x([(-1.97, 3.12), (0., 4.10), (1.97, 3.12),
               (1.97, 2.98), (0., 3.91), (-1.97, 2.98)], -3.05, 3.05, "thatch")
    for y in (-1.6, 1.6):
        b.box((0, y, 2.93), (5.8, .16, .24), "timber")
    b.box((0, 1.76, 2.48), (1.26, .14, .84), "iron")
    for x in (-.42, .42):
        b.post((x, 1.76, 2.85),(x, 1.76, 3.03), .035, .035, "rope")
    b.box((0, 1.87, 2.40), (.58, .09, .33), "sign")
    for x in (-.195, .195):
        b.post((x, 1.87, 2.50),(x, 1.87, 2.68), .045, .045, "sign")
    b.post((-.19, 1.87, 2.68),(.19, 1.87, 2.68), .045, .045, "sign")
    b.box((0, 1.935, 2.42), (.075, .03, .15), "iron")
    city_fittings.vault(b)
    return b.finish()
