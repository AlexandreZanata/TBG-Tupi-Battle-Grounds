"""Grand Frontier Ranch district architecture (ADR-0051): monumental gate, palisade and plaque.

The gate's origin is its west tower; the east tower stands 13 m along +X, leaving a 10 m
passage clear to 4.5 m. The palisade is a 12 m tile and the plaque's blank face looks to -Y:
the client shows each exhibit's text on screen, so nothing here bakes lettering.
"""

from math import cos, pi, sin

from mathutils import Euler

from .industry import hide
from .ranch_kit import GRADE, palisade, skull

EAST_TOWER = 13.0


def pyramid(b, x, y, z, half, height, material):
    """A square hipped cap with a short flared eave."""
    def ring(r, h):
        return [(x + r * cos(a), y + r * sin(a), z + h) for a in (pi / 4, 3 * pi / 4, 5 * pi / 4, 7 * pi / 4)]

    r = half * 1.4142
    b.tube([ring(r, 0), ring(r * 0.94, 0.22), ring(0.08, height)], material)


def tower_base(b, x):
    b.box((x, 0, 1.05), (3.0, 3.0, 2.7), "stone", taper_top=0.95)
    if not b.middle:
        return
    courses = (0.25, 1.05, 1.85) if b.close else (0.5, 1.6)
    for z in courses:
        for sx in (-1, 1):
            for sy in (-1, 1):
                b.stone_block((x + sx * 1.33, sy * 1.33, z), (0.62, 0.62, 0.7), b.rng)
    b.box((x, 0, 2.45), (3.2, 3.2, 0.22), "timber")


def tower_upper(b, x):
    sides = 7 if b.close else 5
    for sx in (-1, 1):
        for sy in (-1, 1):
            b.post((x + sx * 1.32, sy * 1.32, 2.4), (x + sx * 1.3, sy * 1.3, 7.05), 0.17, 0.15, "timber",
                   sides=sides, segments=1)
    for sy in (-1, 1):
        b.box((x, sy * 1.27, 4.4), (2.5, 0.12, 3.9), "planks")
        b.box((x + sy * 1.27, 0, 4.4), (0.12, 2.5, 3.9), "planks")
    levels = (2.62, 4.35, 6.25) if b.middle else (6.25,)
    for z in levels:
        for sy in (-1, 1):
            b.beam((x - 1.5, sy * 1.36, z), (x + 1.5, sy * 1.36, z), 0.09)
            b.beam((x + sy * 1.36, -1.5, z), (x + sy * 1.36, 1.5, z), 0.09)
    # Arrow slits on the city face and the ranch face.
    for sy in (-1, 1):
        b.box((x, sy * 1.33, 5.0), (0.16, 0.06, 0.7), "pitch")
    gallery(b, x)
    pyramid(b, x, 0, 7.05, 2.05, 1.75, "thatch")
    b.beam((x, 0, 8.6), (x, 0, 9.25), 0.05)
    if b.middle:
        for s in (-1, 1):
            b.path([(x, 0, 9.05), (x + s * 0.28, -0.05, 9.3), (x + s * 0.36, -0.1, 9.62)], [0.05, 0.035, 0.012], "bone")


def gallery(b, x):
    b.box((x, 0, 6.5), (3.5, 3.5, 0.18), "planks")
    if not b.middle:
        return
    for sy in (-1, 1):
        b.beam((x - 1.72, sy * 1.72, 7.0), (x + 1.72, sy * 1.72, 7.0), 0.05)
        b.beam((x + sy * 1.72, -1.72, 7.0), (x + sy * 1.72, 1.72, 7.0), 0.05)
    if b.close:
        for i in range(-1, 2):
            for sy in (-1, 1):
                b.beam((x + i * 0.85, sy * 1.72, 6.58), (x + i * 0.85, sy * 1.72, 7.0), 0.035)
                b.beam((x + sy * 1.72, i * 0.85, 6.58), (x + sy * 1.72, i * 0.85, 7.0), 0.035)


def sconce(b, x, y):
    """A fire bowl on an iron-free timber bracket, held off the tower's city face."""
    b.beam((x, y + 0.05, 3.15), (x, y - 0.38, 2.86), 0.045)
    b.beam((x, y + 0.05, 2.45), (x, y - 0.38, 2.78), 0.04)
    b.turned(x, y - 0.38, 2.62, [(0, 0.06), (0.1, 0.17), (0.17, 0.21), (0.19, 0.18)], "pot", 9)
    b.crystal(x, y - 0.38, 2.72, 0.11, 0.32 if b.middle else 0.26, "amber")


def lintel(b):
    mid = EAST_TOWER / 2
    b.box((mid, 0, 5.3), (EAST_TOWER - 2.8, 0.75, 0.62), "timber")
    b.box((mid, 0, 6.42), (EAST_TOWER - 2.4, 0.55, 0.42), "timber")
    struts = (1.8, 3.6, 9.4, 11.2) if b.middle else (2.5, 10.5)
    for x in struts:
        b.box((x, 0, 5.9), (0.26, 0.4, 0.68), "timber")
    if b.middle:
        # A painted zigzag along the city face of the lower beam.
        for i in range(10 if b.close else 6):
            x = 2.0 + i * (9.0 / (9 if b.close else 5))
            mat = "ochre" if i % 2 else "madder"
            b.prism([(x - 0.3, 5.12), (x, 5.48), (x + 0.3, 5.12)], -0.4, -0.375, mat)
    emblem(b, mid, 0.0, 7.05)
    skull(b, mid, -0.78, 5.98, 2.0, 0.0, "horned")
    # Two great tusks frame the skull, curving forward and up from the lintel.
    for s in (-1, 1):
        b.path([(mid + s * 1.1, -0.42, 5.55), (mid + s * 1.75, -0.78, 5.75), (mid + s * 2.05, -1.05, 6.3),
                (mid + s * 1.85, -1.1, 6.85)], [0.17, 0.15, 0.11, 0.03], "bone")
        if b.middle:
            b.turned(mid + s * 1.12, -0.42, 5.48, [(0, 0.2), (0.14, 0.2)], "rope", 8)
    if b.middle:
        for x in (3.4, EAST_TOWER - 3.4):
            b.beam((x, 0, 4.99), (x, 0, 5.12), 0.03, "bronze")
            b.lantern(x, 0, 4.58)


def emblem(b, x, y, z):
    """A carved board with the ranch mark: a three-toed track inside a ring of stakes."""
    b.box((x, y, z), (2.3, 0.14, 0.86), "planks")
    b.box((x, y, z + 0.47), (2.6, 0.22, 0.12), "timber")
    for i, (dx, dz, a) in enumerate(((-0.24, 0.1, 0.5), (0.0, 0.16, 0.0), (0.24, 0.1, -0.5))):
        rot = Euler((0, a, 0))
        b.prism([(x + dx - 0.07, z + dz - 0.12), (x + dx + 0.07, z + dz - 0.12), (x + dx, z + dz + 0.28)],
                y - 0.11, y - 0.07, "ochre", rot=rot, pivot=(x + dx, y, z + dz - 0.12))
    b.turned(x, y - 0.07, z - 0.2, [(0, 0.16), (0.06, 0.16)], "madder", 8, squash=0.25)
    if b.middle:
        for s in (-1, 1):
            b.box((x + s * 1.0, y - 0.08, z), (0.08, 0.04, 0.6), "madder")


def ranch_gate(b):
    # Two stone-and-timber towers carry a carved double lintel over the 10 m passage.
    for x in (0.0, EAST_TOWER):
        tower_base(b, x)
        tower_upper(b, x)
        b.banner(x, -1.56, 6.05, 1.4, 2.1, "madder" if x else "ochre")
        b.banner(x, 1.56, 6.05, 1.4, 2.1, "ochre" if x else "madder")
        for sx in (-1, 1):
            sconce(b, x + sx * 1.02, -1.5)
    lintel(b)
    if b.close:
        for x in (1.62, EAST_TOWER - 1.62):
            b.rope_wrap((x, 0, 5.3), (0, 0, 1), 0.48, 0.5, 2, 0.03)


def ranch_palisade(b):
    # A 12 m tile of sharpened logs, braced on the +Y side every 3 m.
    palisade(b, (-6.0, 0.0), (6.0, 0.0), 3.2, 0.2, inner=1)
    for x in (-4.5, -1.5, 1.5, 4.5):
        b.post((x, 0.39, GRADE), (x, 0.22, 2.25), 0.1, 0.08, "timber", sides=6 if b.close else 5, segments=1)
    if not b.middle:
        return
    skull(b, 2.1, -0.36, 2.25, 0.55, 0.0, "theropod")
    hide(b, -3.1, -0.27, 1.75, 0.95, 1.1, "leather")
    if b.close:
        for i, x in enumerate((-4.95, 4.2)):
            b.beam((x, -0.3, 2.5), (x, -0.3, 1.95), 0.012, "rope")
            b.turned(x, -0.3, 1.78, [(0, 0.035), (0.17, 0.05), (0.2, 0.01)], "bone", 6)


def ranch_plaque(b):
    # A carved board lashed to a post; the pale face is left blank for the on-screen card.
    b.post((0, 0, GRADE), (0, 0, 1.48), 0.065, 0.055, "timber", sides=7 if b.close else 5, segments=1)
    b.box((0, -0.08, 1.18), (0.7, 0.07, 0.46), "planks")
    b.box((0, -0.12, 1.18), (0.56, 0.02, 0.34), "linen")
    b.prism([(-0.44, 1.42), (0.44, 1.42), (0.0, 1.62)], -0.2, 0.06, "thatch")
    if not b.middle:
        return
    for z in (0.97, 1.39):
        b.box((0, -0.12, z), (0.7, 0.04, 0.05), "timber")
    for x in (-0.33, 0.33):
        b.box((x, -0.12, 1.18), (0.05, 0.04, 0.46), "timber")
    b.turned(0, 0, 1.0, [(0, 0.075), (0.06, 0.075)], "rope", 7)
    if b.close:
        b.turned(0, 0, 1.33, [(0, 0.075), (0.06, 0.075)], "rope", 7)
        b.beam((0.3, -0.12, 0.95), (0.3, -0.12, 0.82), 0.008, "rope")
        b.turned(0.3, -0.12, 0.66, [(0, 0.02), (0.13, 0.034), (0.16, 0.008)], "bone", 6)
