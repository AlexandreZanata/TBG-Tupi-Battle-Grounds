"""Grand Frontier Ranch pens (ADR-0051): one enclosure generator dressed per family.

A pen is W x D metres, centred on the origin, its visitor front at -Y. Walls run on the outer
edge of the rectangle, which is the authoritative obstacle. The front is a low viewing rail
with lantern posts and corridor-side troughs; the roam floor stays clear, so shelters, perches
and stores sit in the back band and solid props within 0.8 m of a fence.
"""

from .ranch_kit import (GRADE, bedding, boulders, fern_bed, keeper_gate, lamp_post, meat_post, pool, rails,
                        ribcage, shelter, sheaf, skull, snag, trough)
from .ranch_walls import heavy_wall, log_fence, log_wall, pole_fence, stepped, stone_wall


def enclose(b, w, d, wall, height, lamps, gate, troughs, inset=0.2, hung=True, fit_gate=False):
    """Back and side walls stepping down to a viewing front with a keeper's gate."""
    hw, hd = w / 2, d / 2
    back = hd - inset
    y = -hd + 0.12
    # Corner posts and front lamp posts stand where runs meet, so the runs leave those ends.
    wall(b, (-hw + inset, back), (hw - inset, back), height, -1, 3)
    for s in (-1, 1):
        x = s * (hw - inset)
        wall(b, (x, back), (x, y), stepped(height), -s, 3)
        b.post((x, back, GRADE), (x, back, height + 0.35), 0.27, 0.23, "timber", sides=7 if b.close else 5,
               segments=1)
    lights = [(x, y) for x in (-hw + inset, hw - inset, *lamps)]
    span = w - 2 * inset
    if fit_gate:
        # Fasten continuous rails to the jambs instead of rounding the opening to whole bays.
        left_jamb, right_jamb = (gate - 0.8, y), (gate + 0.8, y)
        rails(b, (-hw + inset, y), left_jamb, skip=(*lights, left_jamb))
        rails(b, right_jamb, (hw - inset, y), skip=(*lights, right_jamb))
    else:
        rails(b, (-hw + inset, y), (hw - inset, y), gap=((gate + hw - inset) / span, 1.7), skip=lights)
    keeper_gate(b, gate, y, 1.6, True, hung)
    for x, _ in lights:
        lamp_post(b, x, y)
    for x, fill in troughs:
        trough(b, x, -hd + 0.55, 1.6, fill)


def perch(b, x0, x1, y, z):
    """A horizontal perching log on forked posts."""
    for x in (x0 + 0.2, x1 - 0.2):
        b.post((x, y, GRADE), (x, y, z), 0.11, 0.09, "timber", sides=6 if b.close else 5, segments=1)
    b.post((x0, y, z + 0.1), (x1, y, z + 0.14), 0.15, 0.13, "timber", sides=7 if b.close else 5, segments=2,
           crook=0.05, rng=b.rng)


def outcrop(b, x, y):
    """A stacked rock outcrop the raptors climb: a tall slab, a shelf and scree."""
    b.stone_block((x, y + 0.3, 1.05), (1.6, 1.3, 2.3), b.rng)
    b.stone_block((x + 1.0, y - 0.15, 0.55), (1.3, 1.1, 1.2), b.rng)
    b.stone_block((x - 0.6, y - 0.35, 1.95), (1.2, 1.0, 0.45), b.rng, "slate")
    boulders(b, x + 0.5, y - 0.9, 4 if b.close else 2, 0.5, 0.7)


def ranch_pen_raptor(b):
    # Tall palisade, a rock outcrop with leaning perches, a lean-to and feeding posts.
    enclose(b, 14, 11, log_wall(0.19), 3.5, (-1.75, 1.75), -5.6, ((-2.0, "bluepot"), (2.0, "madder")))
    outcrop(b, -4.3, 4.3)
    snag(b, -1.6, 4.7, 3.9)
    bedding(b, -0.4, 3.4, 1.0, 0.7)
    b.post((-5.9, 2.9, 0.0), (-3.9, 4.4, 1.75), 0.14, 0.11, "timber", sides=7 if b.close else 5, segments=2,
           crook=0.06, rng=b.rng)
    b.post((-1.9, 3.0, 0.05), (-3.6, 4.0, 1.35), 0.12, 0.1, "timber", sides=7 if b.close else 5, segments=2,
           crook=0.05, rng=b.rng)
    perch(b, 0.4, 3.4, 4.6, 1.15)
    shelter(b, 4.9, 4.3, 3.2, 1.9, 2.15, 2.6)
    bedding(b, 4.9, 4.3, 1.4, 0.9)
    meat_post(b, -0.9, 3.25)
    meat_post(b, 2.3, 3.0)
    if b.middle:
        skull(b, 0.0, 5.05, 2.55, 0.65, 3.1416, "raptor")
        ribcage(b, 6.0, 2.95, 0.25, 1.2, 0.4, 0.4, 4)


def carcass_frame(b, x, y):
    """An A-frame hanging a stripped carcass: ribs and two haunches on ropes."""
    for s in (-1, 1):
        b.beam((x + s * 1.1, y - 0.45, GRADE), (x + s * 0.95, y, 2.75), 0.09)
        b.beam((x + s * 1.1, y + 0.45, GRADE), (x + s * 0.95, y, 2.75), 0.09)
    b.beam((x - 1.15, y, 2.72), (x + 1.15, y, 2.72), 0.08)
    b.beam((x, y, 2.7), (x, y, 2.3), 0.016, "rope")
    ribcage(b, x, y, 2.25, 1.15, 0.42, 1.5708, 5)
    if b.middle:
        for s in (-1, 1):
            b.beam((x + s * 0.65, y, 2.7), (x + s * 0.65, y, 2.15), 0.014, "rope")
            b.turned(x + s * 0.65, y, 1.45, [(0, 0.06), (0.25, 0.2), (0.6, 0.17), (0.72, 0.05)], "madder", 8,
                     squash=0.7)


def ranch_pen_carnotaurus(b):
    # A double palisade, a deep shelter, a hanging carcass and horned trophies on the posts.
    enclose(b, 11, 14, heavy_wall, 3.8, (0.0,), 4.3, ((-1.1, "bluepot"), (1.1, "madder")), inset=0.27)
    shelter(b, 1.9, 5.1, 5.6, 3.0, 3.0, 3.55, ("planks", "thatch", "planks"))
    bedding(b, 1.9, 5.2, 2.4, 1.2)
    carcass_frame(b, -3.1, 4.6)
    if b.middle:
        for s in (-1, 1):
            skull(b, s * 5.0, 6.5, 3.55, 0.75, 3.1416, "horned")
        for x in (0.2, 3.6):
            b.beam((x, 3.6, 2.92), (x, 3.6, 2.5), 0.014, "rope")
            b.turned(x, 3.6, 1.95, [(0, 0.05), (0.16, 0.18), (0.42, 0.15), (0.55, 0.04)], "madder", 8, squash=0.7)


def wallow(b, x, y):
    """A dark mud wallow with a puddle and the stones the animal rubs its plates on."""
    bedding(b, x, y, 1.8, 1.25, "pitch")
    b.turned(x + 0.3, y - 0.1, -0.03, [(0, 0.8), (0.09, 0.76)], "bluepot", 10, squash=0.6)
    boulders(b, x - 1.9, y + 0.6, 3 if b.middle else 2, 0.6, 0.5)


def ranch_pen_ankylosaurus(b):
    # Low dry-stone walls, a wide thatched shelter, a mud wallow and fern beds.
    enclose(b, 14, 15, stone_wall, 1.4, (-0.25,), 5.3, ((-1.6, "bluepot"), (1.3, "leaf")), inset=0.4)
    shelter(b, -2.3, 5.75, 6.4, 2.4, 2.6, 3.1)
    bedding(b, -2.3, 5.8, 2.6, 1.0)
    wallow(b, 3.8, 5.3)
    fern_bed(b, 5.6, 4.3, 2, 0.6)
    fern_bed(b, -5.6, 4.4, 2, 0.6)
    if b.middle:
        b.post((-0.4, 4.0, 0.25), (1.4, 4.1, 0.28), 0.3, 0.28, "timber", sides=8 if b.close else 6, segments=2,
               crook=0.04, rng=b.rng)
        skull(b, 6.55, 6.9, 1.85, 0.55, 3.1416, "theropod")


def fodder_stack(b, x, y, count):
    """Fresh fodder bales and sheaves, stacked for an animal that has not arrived."""
    for i in range(count if b.middle else max(1, count // 2)):
        b.box((x, y + i * 0.62, 0.22), (0.55, 0.55, 0.45), "thatch")
        if b.close:
            b.box((x, y + i * 0.62, 0.22), (0.57, 0.08, 0.47), "rope")
    if b.middle:
        b.box((x, y + 0.3, 0.66), (0.55, 0.55, 0.45), "thatch")


def ranch_pen_parasaurolophus(b):
    # An airy pole fence, a tall open shelter, a pool and fern beds.
    enclose(b, 15, 14, pole_fence, 3.0, (0.0,), -5.5, ((1.6, "bluepot"), (-1.6, "leaflight")), fit_gate=True)
    shelter(b, 4.0, 5.5, 5.0, 2.2, 4.2, 4.6)
    pool(b, -1.2, 5.4, 1.5, 0.95)
    fern_bed(b, -5.4, 5.3, 2)
    fern_bed(b, -3.4, 5.9, 1)
    fodder_stack(b, 6.85, -5.3, 4)
    for i, (x, y) in enumerate(((6.9, -1.6), (6.85, -0.9), (6.95, -0.2))):
        if i < 2 or b.middle:
            sheaf(b, x, y, 1.1, "leaflight" if i % 2 else "thatch")


def salt_lick(b, x, y):
    b.post((x, y, GRADE), (x, y, 0.55), 0.3, 0.28, "timber", sides=7 if b.close else 5, segments=1)
    b.stone_block((x, y, 0.72), (0.62, 0.5, 0.36), b.rng, "bone")


def log_barrier(b, x0, x1, y):
    """A heavy log on crossed trestles that a triceratops can lean and push against."""
    for x in (x0 + 0.3, x1 - 0.3):
        for s in (-1, 1):
            b.beam((x, y + s * 0.5, GRADE), (x, y - s * 0.1, 1.0), 0.09)
    b.post((x0, y, 0.95), (x1, y, 0.98), 0.24, 0.22, "timber", sides=8 if b.close else 5, segments=2, crook=0.04,
           rng=b.rng)


def ranch_pen_triceratops(b):
    # Massive log rails, salt licks, a push barrier and a frilled totem.
    enclose(b, 16, 12, log_fence, 2.2, (0.0,), 6.0, ((-1.6, "bluepot"), (1.6, "leaf")), inset=0.28)
    salt_lick(b, -5.6, 4.3)
    salt_lick(b, -4.4, 4.9)
    salt_lick(b, 5.2, 4.6)
    log_barrier(b, -1.8, 2.6, 3.5)
    for x in (0.2, 3.3):
        b.post((x, 5.2, GRADE), (x, 5.2, 2.4), 0.3, 0.27, "timber", sides=7 if b.close else 5, segments=1)
    b.post((-2.6, 5.4, GRADE), (-2.6, 5.4, 2.1), 0.14, 0.12, "timber", sides=6 if b.close else 5, segments=1)
    skull(b, -2.6, 5.25, 2.35, 0.9, 3.1416, "frill")
    fodder_stack(b, 7.35, -4.6, 3)
