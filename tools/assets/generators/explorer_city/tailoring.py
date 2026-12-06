"""Explorer's outfitter: dye yard, cutting table, dressed forms and stores of cloth and hide."""

from math import cos, pi, sin

DYES = ("indigo", "madder", "ochre", "teal", "linen")
# A stretched hide with four legs, in units of its frame's half-extent.
HIDE = (
    (-0.55, -1.0),
    (-0.22, -0.70),
    (0.22, -0.70),
    (0.55, -1.0),
    (0.80, -0.42),
    (0.62, 0.02),
    (0.82, 0.50),
    (0.52, 1.0),
    (0.20, 0.74),
    (-0.20, 0.74),
    (-0.52, 1.0),
    (-0.82, 0.50),
    (-0.62, 0.02),
    (-0.80, -0.42),
)
# Riding boot side profile (y toward the street, z up), heel at the back.
BOOT = ((0.07, 0.0), (-0.19, 0.0), (-0.21, 0.05), (-0.17, 0.09), (-0.06, 0.11), (-0.05, 0.40), (0.08, 0.40))


def drape(b, x0, x1, y, top, bottom, material, sway=0.05):
    # A dyed length hangs from its rail with a slow wave, so it reads as cloth rather than a board.
    rows = (5, 4, 3)[b.lod]
    rings = []
    for i in range(rows):
        t = i / (rows - 1)
        z = top + (bottom - top) * t
        yy = y + sway * sin(t * 2.6 + x0 * 3)
        rings.append([(x0, yy, z), (x1, yy, z), (x1, yy + 0.022, z), (x0, yy + 0.022, z)])
    b.tube(rings, material)


def vat(b, x, y, r, dye):
    h = r * 1.3
    b.turned(x, y, 0, [(0, r * 0.9), (h, r), (h + 0.01, r * 0.88), (h - 0.07, r * 0.88)], "planks", 12)
    b.turned(x, y, h - 0.09, [(0, r * 0.89), (0.03, r * 0.89)], dye, 12)
    if b.middle:
        for z in (0.22 * h, 0.74 * h):
            b.turned(x, y, z, [(0, r * (0.93 + 0.07 * z / h) + 0.012), (0.05, r * (0.93 + 0.07 * z / h) + 0.012)], "iron", 12)


def dye_yard(b):
    # Tall drying rails beside the shop fly freshly dyed lengths, the trade's sign from the street.
    for x in (-3.05, -1.52):
        b.beam((x, 0.55, 0.02), (x, 0.55, 3.06), 0.075)
    b.beam((-3.17, 0.55, 2.93), (-1.40, 0.55, 2.93), 0.05)
    lengths = ((-2.95, -2.57, 1.02, "indigo"), (-2.50, -2.12, 1.34, "madder"), (-2.05, -1.66, 0.90, "ochre"))
    for x0, x1, bottom, mat in lengths:
        drape(b, x0, x1, 0.49, 2.91, bottom, mat)
    vat(b, -2.42, -0.95, 0.40, "indigo")
    if b.middle:
        vat(b, -1.70, -1.42, 0.27, "madder")
        b.beam((-2.62, -1.02, 0.36), (-2.15, -1.12, 1.18), 0.022, "timber")


def valance(b, x0, x1, y, z):
    # A scalloped dyed trim along the eave advertises the cloth trade.
    count = (12, 9, 6)[b.lod]
    w = (x1 - x0) / count
    for i in range(count):
        a, c = x0 + i * w, x0 + (i + 1) * w
        mid = (a + c) / 2
        b.prism(
            [(a, z), (c, z), (c - 0.03, z - 0.20), (mid, z - 0.31), (a + 0.03, z - 0.20)],
            y - 0.02,
            y + 0.02,
            DYES[i % 4],
        )


def dress_form(b, x, y, garment, hem):
    """A padded torso form on a tripod, dressed in a tunic over a flared hem."""
    b.stand(x, y, 1.02)
    b.turned(x, y, 0.55, [(0, 0.29), (0.14, 0.27), (0.34, 0.23), (0.48, 0.20)], hem, 12, 0.74)
    b.turned(
        x,
        y,
        0.98,
        [(0, 0.20), (0.15, 0.215), (0.30, 0.18), (0.47, 0.205), (0.57, 0.215), (0.63, 0.175), (0.68, 0.08), (0.72, 0.05)],
        garment,
        12,
        0.70,
    )
    b.turned(x, y, 1.27, [(0, 0.19), (0.05, 0.19)], "leather", 12, 0.72)


def explorer_form(b, x, y):
    # The Explorer set: belted tunic and a broad-brimmed trail hat on a carved head.
    dress_form(b, x, y, "ochre", "leather")
    b.turned(x, y, 1.69, [(0, 0.04), (0.06, 0.045), (0.09, 0.08), (0.18, 0.10), (0.27, 0.085), (0.32, 0.025)], "timber", 10, 0.92)
    b.turned(x, y, 1.90, [(0, 0.27), (0.025, 0.27), (0.03, 0.13), (0.15, 0.115), (0.17, 0.05)], "leather", 12)


def mantle(b, x, y, top, bottom, r0, r1, material):
    # An open cloak wraps the back and shoulders; its edges hang free at the front.
    n = (8, 6, 4)[b.lod]
    arc = [-0.35 + (pi + 0.7) * i / (n - 1) for i in range(n)]
    rings = []
    for z, r in ((top, r0), ((top + bottom) / 2, (r0 + r1) * 0.52), (bottom, r1)):
        outer = [(x + r * cos(a), y + 0.82 * r * sin(a), z) for a in arc]
        inner = [(x + (r - 0.03) * cos(a), y + 0.82 * (r - 0.03) * sin(a), z) for a in reversed(arc)]
        rings.append(outer + inner)
    b.tube(rings, material)


def hunter_form(b, x, y):
    # The Hunter set: leather jerkin, hooded mantle in the city's teal dye.
    dress_form(b, x, y, "leather", "linen")
    mantle(b, x, y, 1.63, 0.78, 0.245, 0.33, "teal")
    b.turned(x, y + 0.02, 1.64, [(0, 0.17), (0.12, 0.16), (0.25, 0.125), (0.34, 0.03)], "teal", 10, 0.95)


def bolt_shelf(b, x, y, w, levels):
    # Bolts lie end-on to the street so their dyed faces read as one palette.
    for px in (x - w / 2, x + w / 2):
        b.beam((px, y - 0.22, 0.02), (px, y - 0.22, levels[-1] + 0.40), 0.045)
    sides = (10, 8, 6)[b.lod]
    for k, z in enumerate(levels):
        b.box((x, y, z), (w + 0.10, 0.52, 0.05), "planks")
        count = int((w - 0.06) / 0.25)
        for i in range(count if b.middle else count // 2):
            step = 0.25 if b.middle else 0.50
            xx = x - w / 2 + 0.15 + i * step
            mat = DYES[(i + 2 * k) % len(DYES)]
            b.post((xx, y - 0.25, z + 0.14), (xx, y + 0.21, z + 0.14), 0.11, 0.11, mat, sides=sides, segments=1)


def hide_frame(b, x, y, w, h, z0):
    """A pegged stretcher carrying one scraped hide toward the street."""
    for px in (x - w / 2, x + w / 2):
        b.beam((px, y, 0.02), (px, y, z0 + h + 0.10), 0.05)
    for pz in (z0, z0 + h):
        b.beam((x - w / 2 - 0.07, y, pz), (x + w / 2 + 0.07, y, pz), 0.04)
    b.prism([(x + u * w * 0.44, z0 + h / 2 + v * h * 0.44) for u, v in HIDE], y - 0.014, y + 0.014, "leather")
    if b.close:
        for u, v in HIDE[::2]:
            px = x + u * w * 0.44
            pz = z0 + h / 2 + v * h * 0.44
            edge = (x + (w / 2 if u > 0 else -w / 2), y, pz) if abs(u) > 0.6 else (px, y, z0 + (h if v > 0 else 0))
            b.beam((px, y, pz), edge, 0.009, "rope")


def cutting_table(b, x, y):
    b.table(x, y, 2.30, 0.88)
    b.box((x - 0.15, y + 0.02, 0.918), (1.55, 0.70, 0.016), "indigo")
    b.box((x - 0.15, y - 0.437, 0.81), (1.55, 0.016, 0.22), "indigo")
    sides = (10, 8, 6)[b.lod]
    b.post((x + 0.86, y - 0.30, 1.01), (x + 0.86, y + 0.32, 1.01), 0.10, 0.10, "madder", sides=sides, segments=1)
    if b.middle:
        b.beam((x - 0.88, y - 0.22, 0.935), (x + 0.45, y - 0.22, 0.935), 0.013, "bronze")
        b.box((x - 0.35, y + 0.12, 0.93), (0.48, 0.30, 0.012), "linen")
    if b.close:
        for dy in (-0.07, 0.07):
            b.beam((x + 0.18, y + 0.05 + dy, 0.932), (x + 0.48, y + 0.05 - dy, 0.932), 0.011, "iron")


def travel_pack(b, x, y, z):
    """A rucksack with its rolled bedding hangs from a peg on the street-side post."""
    b.beam((x, y + 0.12, z + 0.56), (x, y - 0.10, z + 0.60), 0.022)
    b.box((x, y - 0.13, z + 0.25), (0.40, 0.20, 0.50), "leather", taper_top=0.88)
    b.box((x, y - 0.245, z + 0.14), (0.28, 0.07, 0.20), "leather")
    b.box((x, y - 0.17, z + 0.44), (0.40, 0.14, 0.13), "madder")
    b.post((x - 0.27, y - 0.13, z + 0.59), (x + 0.27, y - 0.13, z + 0.59), 0.085, 0.085, "teal", sides=(10, 8, 6)[b.lod], segments=1)
    if b.close:
        for dx in (-0.15, 0.15):
            b.rope_wrap((x + dx, y - 0.13, z + 0.59), (1, 0, 0), 0.09, 0.03, 1, 0.012, "leather")


def boots(b, x, y, z):
    for dx in (-0.075, 0.075):
        b.prism_x([(y + py, z + pz) for py, pz in BOOT], x + dx - 0.05, x + dx + 0.05, "leather")


def workshop(b):
    # A thatched cutting room beside the dye yard, open to the street on its long side.
    b.frame(0.95, 0.30, 4.10, 2.30, 2.90, 2.90)
    b.canopy(0.95, 0.30, 4.60, 3.30, 2.80, 0.95, ["thatch", "thatch"])
    valance(b, -1.35, 3.25, -1.36, 2.80)
    b.box((0.95, 1.52, 1.42), (4.0, 0.08, 2.70), "planks")
    cutting_table(b, 0.30, -0.70)
    explorer_form(b, 1.86, -1.02)
    hunter_form(b, 2.58, -0.38)
    bolt_shelf(b, 0.80, 1.18, 1.70, (0.55, 1.25))
    hide_frame(b, 2.45, 1.30, 1.05, 1.35, 0.55)
    travel_pack(b, -1.10, -0.85, 1.22)
    if b.middle:
        b.crate((-1.08, -1.45, 0.25), (0.52, 0.48, 0.50))
        boots(b, -1.08, -1.45, 0.50)
        b.lantern(2.70, -1.10, 2.10)


def outfitter(b):
    dye_yard(b)
    workshop(b)
