"""Grand Frontier Ranch hall (ADR-0051): an 18 x 13 m longhouse with the merchant's veranda.

Its front (-Y) holds, left to right, the keeper's quarters, the counter veranda under a
skull-crowned cross gable and two open stable stalls; the west end is an open feed depot.
The counter merchant stands outside the footprint, 1.5 m in front of the wall (y = -8.0).
"""

from mathutils import Euler

from .industry import hide, log
from .ranch_kit import bedding, sheaf, skull
from .ranch import emblem

FRONT, BACK, WEST, EAST = -6.5, 6.5, -9.0, 9.0
EAVE, RIDGE = 3.45, 8.2


def plinth(b):
    b.box((0, 0, -0.2), (18.0, 13.0, 0.7), "stone")
    if b.middle:
        b.box((0, FRONT + 1.0, 0.2), (8.0, 2.0, 0.1), "planks")


def walls(b):
    h, zc = EAVE - 0.15, 0.15 + (EAVE - 0.15) / 2
    b.box((1.0, BACK - 0.1, zc), (16.0, 0.2, h), "planks")
    b.box((EAST - 0.1, 0, zc), (0.2, 13.0, h), "planks")
    b.box((-7.0, 0, zc), (0.2, 13.0, h), "planks")
    b.box((-5.5, FRONT + 0.1, zc), (3.0, 0.2, h), "planks")
    b.box((0, -4.5, zc), (8.0, 0.2, h), "planks")
    b.box((-4.0, -5.5, zc), (0.2, 2.0, h), "planks")
    sides = 7 if b.close else 5
    posts = [(-7.0, FRONT), (-4.0, FRONT), (EAST, FRONT), (EAST, BACK), (-7.0, BACK), (1.0, BACK), (EAST, 0.0)]
    if b.middle:
        posts += [(-3.5, BACK), (5.0, BACK), (-7.0, 0.0)]
    for x, y in posts:
        b.post((x, y, 0.1), (x, y, EAVE + 0.05), 0.16, 0.14, "timber", sides=sides, segments=1)
    if b.middle:
        for y in (FRONT + 0.05, BACK - 0.05):
            b.beam((WEST + 0.4, y, EAVE - 0.05), (EAST, y, EAVE - 0.05), 0.12)


def roof(b):
    # One thatched shell over the whole hall with the west end left open as the depot.
    b.prism_x([(-7.25, 3.25), (-7.15, 3.52), (0, RIDGE + 0.3), (7.15, 3.52), (7.25, 3.25), (0, RIDGE)],
              WEST - 0.6, EAST + 0.55, "thatch")
    for x in (-7.0, EAST - 0.05):
        b.prism_x([(-6.4, EAVE), (6.4, EAVE), (0, RIDGE - 0.35)], x - 0.08, x + 0.08, "planks")
    b.box((0, 0, RIDGE + 0.32), (EAST - WEST + 1.3, 0.7, 0.26), "timber")
    # Weighting poles laid along the thatch, and a smoke louvre on the ridge.
    for t in ((0.3, 0.62) if b.middle else (0.5,)):
        for s in (-1, 1):
            y, z = s * 7.15 * (1 - t), 3.52 + (RIDGE + 0.3 - 3.52) * t + 0.08
            b.beam((WEST - 0.5, y, z), (EAST + 0.45, y, z), 0.09)
    b.box((2.5, 0, RIDGE + 0.62), (2.2, 1.2, 0.5), "planks")
    b.prism_x([(-0.85, RIDGE + 0.85), (0.85, RIDGE + 0.85), (0, RIDGE + 1.3)], 1.3, 3.7, "thatch")
    for x in (WEST - 0.5, EAST + 0.45):
        for s in (-1, 1):
            b.path([(x, 0, RIDGE + 0.3), (x, s * 0.35, RIDGE + 0.75), (x, s * 0.5, RIDGE + 1.25)],
                   [0.08, 0.06, 0.015], "bone")
    if b.middle:
        # The open west gable shows its truss over the depot.
        x = WEST - 0.35
        b.beam((x, -6.6, EAVE - 0.1), (x, 6.6, EAVE - 0.1), 0.12)
        b.beam((x, 0, EAVE - 0.1), (x, 0, RIDGE - 0.1), 0.1)
        for s in (-1, 1):
            b.beam((x, s * 6.6, EAVE - 0.05), (x, 0, RIDGE + 0.05), 0.1)
            b.beam((x, s * 3.0, EAVE - 0.1), (x, 0, 5.4), 0.07)


def cross_gable(b):
    # The veranda gable reaches 1.2 m past the footprint over the merchant's counter.
    b.prism([(-4.75, 3.05), (-4.65, 3.32), (0, 7.55), (4.65, 3.32), (4.75, 3.05), (0, 7.25)],
            FRONT - 1.3, -1.0, "thatch")
    b.box((0, (FRONT - 1.3 - 1.0) / 2, 7.58), (0.5, 5.6, 0.24), "timber")
    y = FRONT - 1.0
    sides = 7 if b.close else 5
    for s in (-1, 1):
        x = s * 3.7
        b.post((x, FRONT + 0.15, 0.1), (x, FRONT + 0.15, EAVE), 0.17, 0.15, "timber", sides=sides, segments=1)
        b.beam((x, -4.4, EAVE - 0.05), (x, y - 0.1, EAVE - 0.05), 0.11)
        b.beam((x, FRONT + 0.15, 2.65), (x, y + 0.2, EAVE - 0.1), 0.07)
    b.beam((-3.95, y, EAVE - 0.08), (3.95, y, EAVE - 0.08), 0.13)
    b.beam((0, y, EAVE - 0.05), (0, y, 7.15), 0.1)
    for s in (-1, 1):
        b.path([(0, y - 0.3, 7.5), (s * 0.4, y - 0.45, 7.95), (s * 0.62, y - 0.55, 8.45)], [0.09, 0.07, 0.015],
               "bone")
    if b.middle:
        for s in (-1, 1):
            b.beam((s * 4.4, y, 3.25), (0, y, 7.2), 0.09)
            b.lantern(s * 2.6, y, EAVE - 0.72)
            b.beam((s * 2.6, y, EAVE - 0.17), (s * 2.6, y, EAVE - 0.08), 0.02, "bronze")
    skull(b, 0, y - 0.3, 4.3, 1.45, 0.0, "horned")
    emblem(b, 0, y - 0.05, 5.75)


def counter(b):
    """The merchant's counter on the veranda edge, with goods and tack on the wall behind."""
    y = FRONT + 0.4
    b.box((0, y, 0.6), (5.6, 0.55, 0.95), "planks")
    b.box((0, y - 0.29, 0.55), (5.0, 0.04, 0.62), "leather")
    b.box((0, y - 0.05, 1.1), (6.0, 0.78, 0.1), "timber")
    goods = [(-2.2, "pot", 0.16), (-1.75, "bluepot", 0.13), (1.9, "pot", 0.14)]
    for x, mat, r in goods if b.middle else goods[:1]:
        b.vessel(x, y, 1.15, r, r * 1.9, mat)
    if b.middle:
        for i in range(3):
            b.box((0.9, y, 1.2 + i * 0.07), (0.8 - i * 0.08, 0.55, 0.06), ("leather", "madder", "leather")[i])
        b.turned(-0.6, y, 1.15, [(0, 0.17), (0.12, 0.17)], "rope", 9)
    shelves(b)


def shelves(b):
    wall = -4.62
    for z in (1.25, 2.05):
        b.box((0, wall + 0.0, z), (6.2, 0.36, 0.06), "planks")
    if not b.close:
        return
    for i, x in enumerate((-2.5, -1.9, -1.3, 1.4, 2.0)):
        b.vessel(x, wall, 1.28, 0.13, 0.26, "pot" if i % 2 else "bluepot")
    for i, x in enumerate((-2.4, -1.5, -0.6)):
        b.turned(x, wall, 2.08, [(0, 0.18), (0.22, 0.2), (0.36, 0.12)], ("linen", "rope", "linen")[i], 8, squash=0.7)
    # A saddle on its peg and coiled reins hang between the shelves.
    b.box((1.5, wall + 0.05, 2.4), (0.75, 0.5, 0.3), "leather", taper_top=0.7)
    b.beam((1.5, wall - 0.1, 2.25), (1.5, wall + 0.12, 2.25), 0.035)
    if b.close:
        b.rope_wrap((2.55, wall, 2.45), (0, 1, 0), 0.22, 0.06, 2, 0.02)
        b.rope_wrap((-0.2, wall, 2.5), (0, 1, 0), 0.18, 0.06, 2, 0.02)


def stalls(b):
    # Two open stalls behind half doors; a raptor head crowns each divider post.
    back = -2.0
    for x in (4.1, 6.5, EAST - 0.15):
        b.box((x, (FRONT + back) / 2, 0.95), (0.14, back - FRONT - 0.3, 1.7), "planks")
        b.post((x, FRONT + 0.2, 0.1), (x, FRONT + 0.2, 2.1), 0.12, 0.1, "timber", sides=6 if b.close else 5,
               segments=1)
        if b.close:
            skull(b, x, FRONT + 0.05, 2.15, 0.28, 0.0, "raptor")
    b.box((6.55, back, 1.7), (4.9, 0.15, 3.2), "planks")
    b.box((6.55, (FRONT + back) / 2, EAVE - 0.1), (4.9, back - FRONT, 0.12), "pitch")
    for i, x in enumerate((5.3, 7.7)):
        if i == 0:
            b.box((x, FRONT + 0.2, 0.75), (2.1, 0.08, 1.2), "planks")
        else:
            b.box((x - 0.55, FRONT - 0.25, 0.75), (0.08, 1.05, 1.2), "planks", rot=Euler((0, 0, -0.35)))
        bedding(b, x, (FRONT + back) / 2 + 0.3, 1.0, 1.6)
        b.box((x, back - 0.35, 1.9), (1.6, 0.5, 0.75), "timber", taper_top=1.25)
        if b.middle:
            b.box((x, back - 0.35, 2.25), (1.45, 0.42, 0.12), "thatch")
            b.box((x + 0.6, back - 0.55, 0.22), (0.7, 0.45, 0.4), "planks")
            b.box((x + 0.6, back - 0.55, 0.42), (0.6, 0.35, 0.03), "bluepot")


def quarters(b):
    # The keeper's quarters: a door ajar, a shuttered window, hides and stacked firewood.
    y = FRONT - 0.02
    b.box((-6.2, y, 1.15), (1.05, 0.06, 2.0), "pitch")
    b.box((-6.65, y - 0.35, 1.15), (0.08, 0.95, 1.95), "planks", rot=Euler((0, 0, 0.45)))
    b.box((-4.9, y, 1.95), (0.9, 0.06, 0.7), "pitch")
    if b.middle:
        for s in (-1, 1):
            b.box((-4.9 + s * 0.68, y - 0.05, 1.95), (0.44, 0.06, 0.78), "planks")
        hide(b, -5.55, y - 0.03, 2.75, 0.8, 0.9, "leather")
        b.lantern(-6.2, y - 0.4, 2.35)
        b.beam((-6.2, y + 0.05, 2.95), (-6.2, y - 0.4, 2.95), 0.04)
    rows = 3 if b.middle else 2
    for r in range(rows):
        for i in range(4 - r):
            yy = FRONT + 0.25
            log(b, (-5.95 + i * 0.27 + r * 0.13, yy - 0.3, 0.13 + r * 0.22),
                (-5.95 + i * 0.27 + r * 0.13, yy + 0.25, 0.13 + r * 0.22), 0.11)


def depot(b):
    # The open west bay: posts under the roof edge, sacks, barrels and fodder sheaves.
    x = WEST + 0.25
    for y in (FRONT + 0.3, 0.0, BACK - 0.3):
        b.post((x, y, 0.1), (x, y, EAVE - 0.05), 0.15, 0.13, "timber", sides=7 if b.close else 5, segments=1)
    for i, y in enumerate((-4.6, -3.95, -3.3, 1.2, 1.85)):
        if i < 3 or b.middle:
            b.turned(-8.0, y, 0.15, [(0, 0.26), (0.32, 0.3), (0.58, 0.18)], ("linen", "rope")[i % 2], 8, squash=0.75)
    for i, y in enumerate((-1.6, -0.8, 3.0, 4.0, 5.0)):
        if i < 2 or b.middle:
            sheaf(b, -8.2 + 0.25 * (i % 2), y, 1.05)
    if b.middle:
        b.barrel((-7.75, 0.4, 0.62), 0.38, 0.95)
        b.crate((-8.0, 2.9, 0.47), (0.7, 0.7, 0.66), yaw=0.2)
        b.lantern(x + 0.2, -2.0, 2.6)
        b.beam((x, -2.0, 3.2), (x + 0.2, -2.0, 3.2), 0.035)
    if b.close:
        b.barrel((-7.8, 1.25, 0.62), 0.38, 0.95)
        b.crate((-7.9, 5.8, 0.38), (0.6, 0.6, 0.56))


def grand_ranch_hall(b):
    plinth(b)
    walls(b)
    roof(b)
    cross_gable(b)
    counter(b)
    stalls(b)
    quarters(b)
    depot(b)
