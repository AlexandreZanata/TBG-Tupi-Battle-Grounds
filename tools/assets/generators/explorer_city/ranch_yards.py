"""Grand Frontier Ranch working yards (ADR-0051): breeding reserve, recovery yard, training ring.

Same frame as the pens: W x D metres centred on the origin with the visitor front at -Y. The
nursery holds no animal yet; the recovery and training floors stay clear for one animal each.
"""

from math import cos, pi, sin, tau

from .ranch_kit import GRADE, bedding, keeper_gate, lamp_post, shelter
from .ranch_pens import enclose
from .ranch_walls import screen_wall, wicker_wall


def nest(b, x, y):
    """An empty sand nesting mound with its hollow and a rim of fern litter."""
    # A sand ring whose lip falls into the scraped hollow.
    b.turned(x, y, -0.05, [(0, 1.15), (0.17, 0.98), (0.3, 0.72), (0.27, 0.5), (0.14, 0.36), (0.1, 0.05)], "linen", 14)
    if b.close:
        for i in range(4):
            b.leaf(x + 0.8 * (i - 1.5) * 0.5, y + 0.75 * (1 if i % 2 else -1), 0.12, 0.6 * i, 0.45, 0.1, 0.05,
                   "leaflight")


def ranch_nursery(b):
    # A reserved breeding plot: wicker fence, empty nests, a warm-stone circle and a hatchery shed.
    hw = hd = 5.9
    # The back run draws both corners; the front corners belong to the lamp posts.
    for a, c, inner, trim in (((-hw, hd), (hw, hd), -1, 0), ((-hw, hd), (-hw, -hd), 1, 3), ((hw, hd), (hw, -hd), -1, 3),
                              ((-hw, -hd), (-0.95, -hd), 1, 1), ((0.95, -hd), (hw, -hd), 1, 2)):
        wicker_wall(b, a, c, 1.05, inner, trim)
    keeper_gate(b, 0.0, -hd, 1.6)
    for x in (-hw, hw):
        lamp_post(b, x, -hd, 2.3)
    for x, y in ((-2.4, -1.4), (1.9, -2.6), (0.6, 1.4)):
        nest(b, x, y)
    if b.middle:
        nest(b, -3.4, 1.9)
    # A ring of warm stones around banked embers.
    count = 8 if b.close else 6
    for i in range(count):
        a = tau * i / count
        b.stone_block((3.4 + 0.75 * cos(a), 2.6 + 0.75 * sin(a), 0.12), (0.36, 0.32, 0.26), b.rng)
    bedding(b, 3.4, 2.6, 0.5, 0.5, "pitch")
    b.crystal(3.4, 2.6, 0.05, 0.12, 0.18, "amber")
    hatchery(b, -3.2, 4.4)
    b.post((2.0, -5.2, GRADE), (2.0, -5.2, 2.6), 0.05, 0.05, "timber", sides=5, segments=1)
    b.banner(2.28, -5.2, 2.55, 0.55, 0.8, "teal")


def hatchery(b, x, y):
    shelter(b, x, y, 3.6, 2.2, 2.2, 2.5)
    for s in (-1, 1):
        b.box((x + s * 1.8, y + 0.1, 0.75), (0.07, 2.0, 1.2), "rope")
    b.box((x, y + 1.1, 0.75), (3.5, 0.07, 1.2), "rope")
    bedding(b, x, y, 1.4, 0.8, "linen")
    for i, dx in enumerate((-1.0, 0.0, 1.0)):
        if i != 1 or b.middle:
            b.vessel(x + dx, y + 0.3, 0.0, 0.3, 0.32, "rope")


def herb_rack(b, x, y):
    for s in (-1, 1):
        b.beam((x + s * 0.7, y, GRADE), (x + s * 0.7, y, 1.9), 0.05)
    b.beam((x - 0.8, y, 1.85), (x + 0.8, y, 1.85), 0.04)
    for i in range(5 if b.middle else 3):
        hx = x - 0.56 + i * (1.12 / (4 if b.middle else 2))
        b.beam((hx, y, 1.83), (hx, y, 1.62), 0.008, "rope")
        b.turned(hx, y, 1.18, [(0, 0.03), (0.3, 0.1), (0.44, 0.05)], ("leaf", "leaflight", "madder")[i % 3], 6)


def ranch_recovery(b):
    # The veterinary yard: hide-screened rails, deep straw, herb racks and a treatment bench.
    enclose(b, 10, 12, screen_wall, 1.6, (), 3.2, ((-2.0, "bluepot"),))
    bedding(b, 0.0, -1.0, 2.6, 2.2)
    b.canopy(0.0, 4.75, 5.4, 2.2, 2.45, 0.22, ["linen", "linen"], angle=0.35)
    for sx in (-2.5, 2.5):
        for sy, h in ((3.75, 2.25), (5.75, 2.6)):
            b.post((sx, sy, GRADE), (sx, sy, h), 0.09, 0.08, "timber", sides=6 if b.close else 5, segments=1)
    herb_rack(b, -3.9, 4.6)
    herb_rack(b, 3.9, 4.7)
    b.table(1.0, 4.85, 1.7, 0.75, 0.82)
    b.turned(-1.4, 4.9, 0.0, [(0, 0.45), (0.32, 0.5), (0.38, 0.46)], "pot", 12)
    b.turned(-1.4, 4.9, 0.33, [(0, 0.44), (0.02, 0.44)], "bluepot", 12)
    if b.middle:
        for i, x in enumerate((0.55, 0.9, 1.35)):
            b.vessel(x, 4.85, 0.82, 0.09, 0.16, "pot" if i % 2 else "bluepot")
        b.box((1.6, 4.85, 0.86), (0.4, 0.35, 0.06), "linen")


def ring_path(hw, hd, r, arc_steps):
    """Outline of a rounded rectangle, counter-clockwise from the front-left straight."""
    corners = ((hw - r, -hd + r, -pi / 2), (hw - r, hd - r, 0.0), (-hw + r, hd - r, pi / 2), (-hw + r, -hd + r, pi))
    points = []
    for cx, cy, a0 in corners:
        for k in range(arc_steps + 1):
            a = a0 + (pi / 2) * k / arc_steps
            points.append((cx + r * cos(a), cy + r * sin(a)))
    return points


def ranch_training_ring(b):
    # A rounded post-and-rail ring over sand, a tethering post and dummies on the perimeter.
    hw, hd = 5.0 - 0.25, 6.0 - 0.25
    outline = ring_path(hw, hd, 1.6, 3 if b.close else 2)
    posts = []
    for i, p in enumerate(outline):
        q = outline[(i + 1) % len(outline)]
        posts.append(p)
        gap = ((q[0] - p[0]) ** 2 + (q[1] - p[1]) ** 2) ** 0.5
        for k in range(1, int(gap / 2.0) + 1 if gap > 2.2 else 1):
            t = k / (int(gap / 2.0) + 1)
            posts.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    sides = 7 if b.close else 5
    gate = (2.36, -hd)
    for i, (x, y) in enumerate(posts):
        b.post((x, y, GRADE), (x, y, 1.4), 0.1, 0.085, "timber", sides=sides, segments=1)
        nx, ny = posts[(i + 1) % len(posts)]
        if abs(y + hd) < 0.01 and abs(ny + hd) < 0.01 and min(x, nx) < gate[0] < max(x, nx):
            continue
        for z in ((0.55, 1.2) if b.middle else (1.0,)):
            b.beam((x, y, z), (nx, ny, z), 0.055)
    keeper_gate(b, gate[0], gate[1], 1.2)
    bedding(b, 0.0, 0.0, 4.3, 5.3, "linen")
    if b.middle:
        for x, y, r in ((-1.8, 2.4, 0.9), (2.0, -1.5, 1.1), (0.6, 3.6, 0.7)):
            bedding(b, x, y, r, r * 0.7, "ochre")
    b.post((0, 0, GRADE), (0, 0, 1.5), 0.16, 0.13, "timber", sides=sides, segments=1)
    b.turned(0, 0, 1.0, [(0, 0.2), (0.06, 0.2)], "bone", 8)
    if b.close:
        b.rope_wrap((0, 0, 1.3), (0, 0, 1), 0.17, 0.12, 2, 0.025)
    for x, y in ((-4.3, 0.0), (4.3, 1.6), (-4.3, -3.4), (4.3, 3.9)):
        dummy(b, x, y)
    for sx in (-1, 1):
        lamp_post(b, sx * 4.85, -5.88, 2.3)
        if b.middle:
            b.stone_block((sx * 4.7, 5.7, 0.15), (0.45, 0.4, 0.35), b.rng)


def dummy(b, x, y):
    """A straw-stuffed hide target on a post with a crossbar."""
    b.post((x, y, GRADE), (x, y, 1.75), 0.08, 0.07, "timber", sides=6 if b.close else 5, segments=1)
    b.beam((x, y - 0.45, 1.45), (x, y + 0.45, 1.45), 0.05)
    b.turned(x, y, 0.85, [(0, 0.12), (0.2, 0.26), (0.62, 0.24), (0.8, 0.1)], "leather", 8, squash=0.8)
    if b.middle:
        b.turned(x, y, 1.62, [(0, 0.12), (0.12, 0.16), (0.24, 0.08)], "thatch", 8)
