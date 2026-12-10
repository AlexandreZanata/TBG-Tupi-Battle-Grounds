"""Productive establishments (ADR-0050): sawmill, basalt quarry, highland mine, tannery, fiber workshop.

Every model faces its counter toward -Y, sits on a sunken plinth so sloped wild ground never
shows a gap, and carries amber lanterns that glow at night.
"""

from math import cos, pi, sin, tau

from mathutils import Euler


def plinth(b, w, d, material="stone"):
    # A foundation that reaches below grade: on a slope its exposed side reads as a footing wall.
    b.box((0, 0, -0.40), (w, d, 0.90), material)


def lamp_post(b, x, y, height=2.2):
    b.footing(x, y, height)
    b.beam((x, y, height - 0.12), (x, y - 0.42, height - 0.12), 0.045)
    b.lantern(x, y - 0.42, height - 0.62)


def counter(b, x, y, w, sign="ochre"):
    """The trading table the attendant serves from, with a price board behind it."""
    b.table(x, y, w, 0.72, 0.96)
    b.board(x, y + 0.55, 1.78, w * 0.8, 0.62, "slate", notes=True)
    if b.middle:
        b.banner(x, y - 0.40, 0.92, w * 0.64, 0.22, sign)


def log(b, a, z_end, radius, crook=0.04):
    b.post(a, z_end, radius, radius * 0.93, "timber", sides=9 if b.close else 6, segments=3, crook=crook, rng=b.rng)
    if b.middle:
        # Pale sawn end grain at the cut faces.
        for end in (a, z_end):
            b.turned(end[0], end[1], end[2] - radius * 0.94, [(0, 0.001), (0.012, 0.001)], "bone", 6)


def log_pile(b, x0, x1, y, rows):
    """Logs laid along X, stacked in a pyramid and chocked by stakes."""
    r = 0.30
    for row in range(rows):
        count = rows - row
        for i in range(count):
            yy = y + (i - (count - 1) / 2) * 2 * r * 1.02
            z = r + row * r * 1.72
            log(b, (x0, yy, z), (x1, yy, z), r * (0.92 + 0.12 * b.rng.random()))
    for side in (-1, 1):
        stake_y = y + side * rows * r * 1.08
        b.beam((x0 + 0.3, stake_y, 0), (x0 + 0.34, stake_y, rows * r * 1.6), 0.055)
        b.beam((x1 - 0.3, stake_y, 0), (x1 - 0.34, stake_y, rows * r * 1.6), 0.055)


def plank_stack(b, x, y, layers, length=2.2, yaw=0.0):
    rot = Euler((0, 0, yaw), "XYZ")
    for i in range(layers):
        b.box((x, y, 0.07 + i * 0.13), (length, 0.92, 0.11), "planks", rot=rot)
        if i % 2 == 0 and b.middle:
            for dx in (-0.8, 0, 0.8):
                b.box((x + dx * cos(yaw), y + dx * sin(yaw), 0.135 + i * 0.13), (0.08, 0.95, 0.04), "timber", rot=rot)


def forest_sawmill(b):
    # A pit-saw shed beside a log yard, a charcoal clamp and resin tapping gear.
    plinth(b, 8.8, 5.8, "planks")
    sx, sy = -0.8, 0.55
    for x in (sx - 2.4, sx + 2.4):
        for y in (sy - 1.75, sy + 1.75):
            b.footing(x, y, 3.05)
    for y in (sy - 1.75, sy + 1.75):
        b.beam((sx - 2.55, y, 2.95), (sx + 2.55, y, 2.95), 0.12)
    b.canopy(sx, sy, 5.4, 3.9, 2.98, 1.12, ["thatch"] * 3)
    # The saw pit: a log on cross bearers and a framed two-man saw standing in its kerf.
    for x in (sx - 1.6, sx + 1.6):
        b.box((x, sy, 0.42), (0.26, 1.6, 0.22), "timber")
        for y in (sy - 0.62, sy + 0.62):
            b.beam((x, y, 0.0), (x, y, 0.34), 0.07)
    log(b, (sx - 2.0, sy, 0.86), (sx + 2.1, sy, 0.86), 0.36, 0.0)
    b.box((sx + 1.25, sy, 0.86), (1.7, 0.7, 0.05), "planks")
    saw_x = sx + 0.4
    for dy in (-0.5, 0.5):
        b.beam((saw_x, sy + dy, 0.25), (saw_x, sy + dy, 2.28), 0.045)
    b.beam((saw_x, sy - 0.55, 2.28), (saw_x, sy + 0.55, 2.28), 0.05)
    b.beam((saw_x, sy - 0.55, 0.32), (saw_x, sy + 0.55, 0.32), 0.05)
    b.box((saw_x, sy, 1.30), (0.012, 0.06, 2.0), "iron")
    for dy in (-0.62, 0.62):
        b.beam((saw_x, sy + dy, 2.28), (saw_x, sy + dy * 1.35, 2.30), 0.032, "rope")
    # Trestles and sawn boards awaiting the counter.
    for y in (-1.95, -1.15):
        for x in (-3.55, -2.35):
            b.beam((x - 0.32, y, 0.0), (x, y, 0.72), 0.045)
            b.beam((x + 0.32, y, 0.0), (x, y, 0.72), 0.045)
        b.box((-2.95, y, 0.76), (1.7, 0.30, 0.07), "planks")
    plank_stack(b, -3.0, 2.25, 5 if b.middle else 3, 2.2)
    # Log yard: raw trunks and a smaller stack of hardwood squared for the armory.
    log_pile(b, 1.9, 4.2, 1.35, 3 if b.middle else 2)
    for i in range(3 if b.middle else 2):
        b.box((3.05, -0.9 + i * 0.05, 0.19 + i * 0.36), (2.0, 0.36, 0.34), "timber")
    # Charcoal clamp: a smoking earth dome over stacked billets.
    cx, cy = 2.75, -2.0
    b.turned(cx, cy, 0, [(0, 0.98), (0.30, 0.95), (0.70, 0.72), (1.02, 0.36), (1.12, 0.06)], "pitch",
             12 if b.middle else 9)
    if b.middle:
        for i in range(6):
            a = tau * i / 6
            b.stone_block((cx + 1.02 * cos(a), cy + 1.02 * sin(a), 0.12), (0.30, 0.26, 0.22), b.rng)
        b.crystal(cx + 0.18, cy - 0.70, 0.46, 0.07, 0.13, "amber")
    # Resin tapping: pails, a bark bale lashed with rope and barrels of pitch.
    for i, (x, y) in enumerate(((0.8, -2.45), (1.25, -2.62), (1.65, -2.3))):
        b.vessel(x, y, 0, 0.17, 0.32, "amber" if i == 1 else "pot")
    b.box((-3.95, 0.2, 0.32), (0.75, 1.15, 0.62), "timber")
    if b.middle:
        b.rope_wrap((-3.95, 0.2, 0.32), (0, 1, 0), 0.45, 0.6, 2, 0.025)
        b.barrel((0.2, 2.45, 0.48), 0.38, 0.96)
        b.barrel((0.95, 2.5, 0.48), 0.38, 0.96)
    counter(b, -1.25, -2.45, 1.7)
    lamp_post(b, -4.15, -2.55)
    lamp_post(b, 1.75, -1.25, 2.4)
    b.lantern(sx - 2.4, sy - 1.95, 2.35)


def basalt_columns(b, x0, x1, y0, y1, low, high):
    """A worked face of hexagonal basalt columns, tallest at the back."""
    step = 0.56 if b.close else 0.74 if b.middle else 0.92
    row = 0
    y = y1
    while y > y0:
        x = x0 + (step * 0.5 if row % 2 else 0)
        while x < x1:
            t = (y - y0) / max(y1 - y0, 1e-3)
            h = low + (high - low) * t * (0.7 + 0.3 * b.rng.random())
            # The far LOD drops the chamfered cap band.
            profile = [(0, step * 0.55), (h - 0.05, step * 0.52), (h, step * 0.42)] if b.middle \
                else [(0, step * 0.55), (h, step * 0.47)]
            b.turned(x, y, 0, profile, "slate" if (row + int(x * 3)) % 3 else "stone", 6)
            x += step
        y -= step * 0.87
        row += 1


def basalt_quarry(b):
    # A stepped basalt face with shear-leg hoist, cutting floor and stacked dressed blocks.
    plinth(b, 8.8, 5.8)
    basalt_columns(b, -4.2, 4.3, 1.0, 2.8, 0.9, 3.7)
    # Shear legs lifting a block off the face.
    hx, hy = 1.9, 0.25
    top = (hx, hy, 3.6)
    for dx, dy in ((-0.9, -0.7), (0.9, -0.7), (0, 0.95)):
        b.beam((hx + dx, hy + dy, 0.02), top, 0.075)
    b.turned(hx, hy, 3.4, [(0, 0.11), (0.14, 0.11)], "iron", 8)
    b.beam((hx, hy, 3.45), (hx, hy, 1.55), 0.022, "rope")
    b.stone_block((hx, hy, 1.15), (0.85, 0.62, 0.72), b.rng, "slate")
    b.beam((hx + 0.9, hy - 0.7, 1.0), (hx + 1.55, hy - 1.5, 0.75), 0.022, "rope")
    if b.middle:
        # A windlass that hauls the rope.
        wx, wy = hx + 1.7, hy - 1.6
        for dy in (-0.42, 0.42):
            b.beam((wx, wy + dy, 0), (wx, wy + dy, 0.85), 0.06)
        b.post((wx, wy - 0.5, 0.75), (wx, wy + 0.5, 0.75), 0.13, 0.13, "timber", sides=8, segments=1)
        b.turned(wx, wy, 0.62, [(0, 0.16), (0.26, 0.16)], "rope", 8)
    # Cutting shed: a lean-to over the dressing bench.
    for x in (-3.9, -1.9):
        b.footing(x, -0.9, 2.6)
        b.footing(x, 0.65, 2.9)
    b.canopy(-2.9, -0.12, 2.5, 1.9, 2.55, 0.42, ["planks", "thatch"], angle=0.25)
    b.table(-2.9, -0.15, 1.8, 0.75, 0.82)
    for i, x in enumerate((-3.4, -2.95, -2.45)):
        b.stone_block((x, -0.15, 0.98), (0.36, 0.30, 0.26), b.rng, "slate" if i % 2 else "stone")
    b.beam((-2.2, 0.15, 0.92), (-1.85, 0.25, 1.05), 0.03, "iron")
    # Dressed stone stacked for sale, flint nodules and limestone in baskets.
    for layer in range(3 if b.middle else 2):
        for i in range(3 - layer):
            b.box((0.3 + i * 0.62 + layer * 0.31, -1.45, 0.2 + layer * 0.39), (0.56, 0.5, 0.38), "stone")
    for x, y in ((3.6, -1.6), (3.95, -0.95), (3.3, -0.85)):
        b.stone_block((x, y, 0.22), (0.62, 0.55, 0.44), b.rng, "slate")
    b.vessel(-0.65, -2.35, 0, 0.30, 0.42, "rope")
    b.vessel(-0.05, -2.45, 0, 0.27, 0.38, "rope")
    if b.middle:
        for i in range(5):
            b.crystal(-0.65 + 0.12 * cos(i * 2.4), -2.35 + 0.12 * sin(i * 2.4), 0.36, 0.07, 0.12, "slate")
        # A loaded sledge on runners.
        b.box((2.85, -1.25, 0.12), (1.3, 0.75, 0.08), "planks")
        for dy in (-0.32, 0.32):
            b.beam((2.15, -1.25 + dy, 0.13), (3.55, -1.25 + dy, 0.05), 0.04)
        b.stone_block((2.85, -1.25, 0.42), (0.75, 0.55, 0.5), b.rng)
    counter(b, -2.85, -2.45, 1.6, "teal")
    lamp_post(b, -4.15, -2.55)
    lamp_post(b, 1.25, -2.55)


def rock_face(b, x0, x1, y0, y1, high):
    """A rough outcrop of piled blocks the adit is driven into."""
    count = 14 if b.close else (10 if b.middle else 7)
    for i in range(count):
        t = i / max(count - 1, 1)
        x = x0 + (x1 - x0) * t + b.rng.uniform(-0.3, 0.3)
        if -1.3 < x < 1.3:
            continue
        y = b.rng.uniform(y0, y1)
        h = high * b.rng.uniform(0.55, 1.0)
        b.stone_block((x, y, h * 0.5), (b.rng.uniform(1.1, 1.8), b.rng.uniform(1.0, 1.5), h), b.rng)
    # The capping slab bridges the portal.
    b.stone_block((0, 2.0, high + 0.05), (3.6, 1.9, 1.3), b.rng)
    for x in (-1.65, 1.65):
        b.stone_block((x, 2.05, high * 0.5), (1.2, 1.7, high), b.rng)


def ore_heap(b, x, y, material, count):
    for i in range(count):
        a = tau * i / count
        r = 0.25 if i else 0.0
        b.stone_block((x + r * cos(a), y + r * sin(a), 0.16 + (0.14 if i == 0 else 0)),
                      (0.36, 0.32, 0.30), b.rng, material)


def highland_mine(b):
    # A timbered adit in the outcrop, rails out to the sorting floor, ore carts and a hoist.
    plinth(b, 8.8, 5.8)
    rock_face(b, -4.3, 4.3, 1.5, 2.8, 3.6)
    # Portal: heavy sets of squared timber and a dark drive behind.
    b.box((0, 1.55, 1.15), (2.0, 0.4, 2.3), "pitch")
    for x in (-1.05, 1.05):
        b.box((x, 1.2, 1.25), (0.32, 0.36, 2.5), "timber")
    b.box((0, 1.2, 2.62), (2.7, 0.42, 0.34), "timber")
    if b.middle:
        b.box((0, 1.0, 2.95), (1.9, 0.12, 0.4), "planks")
        b.prism([(-0.62, 2.84), (0.62, 2.84), (0.55, 3.06), (-0.55, 3.06)], 0.93, 0.95, "ochre")
    # Rails and sleepers out of the drive.
    for x in (-0.38, 0.38):
        b.beam((x, 1.5, 0.12), (x, -2.4, 0.12), 0.03, "iron")
    for i in range(9 if b.middle else 5):
        y = 1.3 - i * (0.45 if b.middle else 0.8)
        b.box((0, y, 0.05), (1.15, 0.18, 0.08), "timber")
    # An ore cart on the rails, heaped with iron ore.
    cy = -0.4
    b.box((0, cy, 0.62), (0.95, 1.25, 0.62), "planks", taper_top=1.12)
    for z in (0.40, 0.86):
        b.box((0, cy, z), (1.0, 1.3, 0.05), "iron")
    for dy in (-0.42, 0.42):
        for x in (-0.38, 0.38):
            b.post((x - 0.05, cy + dy, 0.2), (x + 0.05, cy + dy, 0.2), 0.18, 0.18, "iron", sides=10 if b.close else 6,
                   segments=1)
    for i in range(5 if b.middle else 3):
        b.stone_block((-0.25 + 0.25 * (i % 3), cy - 0.3 + 0.3 * (i // 3), 1.0), (0.32, 0.30, 0.26), b.rng, "pitch")
    # Ore heaps by kind on the sorting floor: iron, copper and mineral fragments.
    ore_heap(b, -2.5, 0.25, "pitch", 6 if b.middle else 4)
    ore_heap(b, -3.35, -0.55, "patina", 5 if b.middle else 3)
    ore_heap(b, 2.6, 0.35, "stone", 5 if b.middle else 3)
    # Crystal seam glinting in the face beside the portal.
    for i in range(5 if b.middle else 3):
        a = -0.5 + i * 0.35
        b.crystal(1.75 + 0.3 * cos(a), 1.05, 0.95 + 0.35 * sin(a * 2), 0.07, 0.36 + 0.12 * (i % 2), "quartz")
    # A hand windlass over a winze, with a kibble bucket.
    wx, wy = 2.85, -1.0
    for dx in (-0.6, 0.6):
        b.beam((wx + dx, wy, 0), (wx + dx, wy, 1.05), 0.07)
    b.post((wx - 0.7, wy, 0.98), (wx + 0.7, wy, 0.98), 0.12, 0.12, "timber", sides=8, segments=1)
    b.turned(wx, wy, 0.86, [(0, 0.15), (0.24, 0.15)], "rope", 8)
    b.beam((wx, wy, 0.86), (wx, wy, 0.45), 0.02, "rope")
    b.vessel(wx, wy, 0.06, 0.2, 0.38, "iron")
    b.box((wx, wy, 0.04), (1.0, 1.0, 0.06), "planks")
    counter(b, -2.4, -2.45, 1.7, "madder")
    if b.middle:
        # Scales for weighing ore on the counter.
        b.beam((-2.0, -2.45, 0.96), (-2.0, -2.45, 1.42), 0.025, "bronze")
        b.beam((-2.28, -2.45, 1.40), (-1.72, -2.45, 1.40), 0.018, "bronze")
        for x in (-2.26, -1.74):
            b.turned(x, -2.45, 1.22, [(0, 0.09), (0.03, 0.09)], "bronze", 8)
        for x, y in ((3.7, -2.2), (4.05, -1.6)):
            b.crate((x, y, 0.3), (0.6, 0.6, 0.6), yaw=0.3)
    for x in (-1.25, 1.25):
        b.lantern(x, 0.95, 2.05)
    lamp_post(b, -4.15, -2.55)
    lamp_post(b, 1.4, -2.55)


def hide(b, x, y, z, w, h, material="leather"):
    """A hide stretched flat: irregular outline with leg points."""
    pts = [
        (-0.30, 0.50), (-0.10, 0.44), (0.10, 0.44), (0.30, 0.50), (0.26, 0.20), (0.36, -0.05),
        (0.28, -0.42), (0.12, -0.32), (-0.12, -0.32), (-0.28, -0.42), (-0.36, -0.05), (-0.26, 0.20),
    ]
    b.prism([(x + px * w, z + pz * h) for px, pz in pts], y - 0.012, y + 0.012, material)


def drying_rack(b, x, y, width, hides):
    for dx in (-width / 2, width / 2):
        b.beam((dx + x, y - 0.35, 0), (dx + x, y, 2.35), 0.06)
        b.beam((dx + x, y + 0.35, 0), (dx + x, y, 2.35), 0.06)
    b.beam((x - width / 2 - 0.12, y, 2.3), (x + width / 2 + 0.12, y, 2.3), 0.055)
    for i, material in enumerate(hides):
        hx = x - width / 2 + (i + 0.5) * width / len(hides)
        hide(b, hx, y, 1.55, 0.95, 1.25, material)
        if b.middle:
            b.beam((hx, y, 2.27), (hx, y, 2.18), 0.012, "rope")


def _tan_supply(b):
    """A gravity feed behind the vats, within the existing work yard."""
    x, y = -0.29, 0.77
    b.turned(x, y, 0.04, [(0, 0.29), (0.25, 0.27), (0.31, 0.23)], "stone", 8)
    b.turned(x, y, 0.35, [(0, 0.22), (0.09, 0.28), (1.08, 0.28), (1.20, 0.20)],
             "patina", 10 if b.middle else 7)
    b.turned(x, y, 1.54, [(0, 0.09), (0.13, 0.09)], "bronze", 8)
    b.path([(x, 0.49, 1.23), (x, 0.08, 1.23), (-0.52, -0.16, 1.23), (-2.59, -0.16, 1.23)],
           0.041, "bronze")
    if b.middle:
        for vat_x in (-2.60, -1.60, -0.60):
            b.beam((vat_x, -0.16, 1.22), (vat_x, -0.22, 0.86), 0.032, "patina")
            b.beam((vat_x - 0.09, -0.25, 1.02), (vat_x + 0.09, -0.25, 1.02), 0.031, "iron")
        for z in (0.51, 1.31):
            b.turned(x, y, z, [(0, 0.288), (0.068, 0.288)], "bronze", 10)
    if b.close:
        b.post((x, 0.52, 1.35), (x, 0.44, 1.35), 0.105, 0.105,
               "bronze", sides=10, segments=1)
        b.post((x, 0.44, 1.35), (x, 0.43, 1.35), 0.077, 0.074,
               "bone", sides=10, segments=1)
        b.beam((x, 0.425, 1.35), (x + 0.039, 0.425, 1.389), 0.011, "iron")


def frontier_tannery(b):
    # Drying racks under the sun, liming and tanning vats, a fleshing beam and finished rolls.
    plinth(b, 6.5, 4.5)
    for x in (-3.0, -0.6):
        b.footing(x, 0.45, 2.7)
        b.footing(x, 2.0, 2.9)
    b.canopy(-1.8, 1.22, 2.9, 1.95, 2.72, 0.5, ["thatch", "thatch"], angle=0.2)
    b.table(-1.8, 1.35, 2.1, 0.8, 0.88)
    for i in range(4 if b.middle else 2):
        b.turned(-2.5 + i * 0.46, 1.35, 0.97, [(0, 0.12), (0.36, 0.12)], "leather", 8, squash=0.6)
    drying_rack(b, 1.55, 1.35, 2.7, ["leather", "madder", "leather"] if b.middle else ["leather", "leather"])
    # Vats: lime, bark tan and finishing oil, sunk in a stone curb.
    for i, (x, liquor) in enumerate(((-2.6, "bone"), (-1.6, "pot"), (-0.6, "ochre"))):
        b.turned(x, -0.45, 0, [(0, 0.47), (0.55, 0.50), (0.62, 0.53), (0.66, 0.47)], "planks", 12)
        b.turned(x, -0.45, 0.52, [(0, 0.43), (0.04, 0.43)], liquor, 12)
        if b.middle:
            for z in (0.18, 0.46):
                b.turned(x, -0.45, z, [(0, 0.505), (0.04, 0.505)], "iron", 12)
    b.beam((-2.9, -0.45, 1.05), (-0.3, -0.45, 1.05), 0.04)
    b.beam((-1.6, -0.45, 1.05), (-1.6, -0.45, 0.55), 0.02, "rope")
    # Fleshing beam leaning on a trestle with a hide over it.
    b.post((0.6, -0.1, 0.05), (1.6, -0.1, 1.0), 0.17, 0.15, "timber", sides=8, segments=2)
    b.beam((1.45, -0.35, 0.0), (1.55, -0.1, 0.95), 0.05)
    b.beam((1.45, 0.15, 0.0), (1.55, -0.1, 0.95), 0.05)
    hide(b, 1.15, -0.1, 0.78, 0.7, 0.55, "leather")
    # Bark for the tan liquor, bones for the glue pot, finished leather on a crate.
    b.box((2.65, -0.55, 0.3), (0.8, 0.95, 0.6), "timber")
    if b.middle:
        b.rope_wrap((2.65, -0.55, 0.3), (0, 1, 0), 0.43, 0.55, 2, 0.022)
        b.vessel(2.75, 0.35, 0, 0.26, 0.42, "pot")
        b.crate((0.6, -1.35, 0.32), (0.64, 0.64, 0.64))
        b.turned(0.6, -1.35, 0.66, [(0, 0.16), (0.42, 0.16)], "leather", 8, squash=0.7)
    _tan_supply(b)
    # A small hide sign and tarnished fascia above the counter's sight line.
    b.box((-1.82, 0.03, 2.59), (1.15, 0.13, 0.32), "timber")
    if b.middle:
        hide(b, -1.82, -0.055, 2.58, 0.53, 0.29, "madder")
    counter(b, -1.5, -1.55, 1.5, "madder")
    lamp_post(b, -3.05, -1.75, 2.1)
    b.lantern(2.85, 1.35, 1.8)


def loom(b, x, y):
    # A floor loom: frame, breast and cloth beams, warp threads and the woven cloth.
    for dx in (-0.75, 0.75):
        for dy in (-0.55, 0.55):
            b.beam((x + dx, y + dy, 0), (x + dx, y + dy, 1.75), 0.05)
        b.beam((x + dx, y - 0.55, 1.75), (x + dx, y + 0.55, 1.75), 0.045)
    b.post((x - 0.8, y - 0.55, 0.95), (x + 0.8, y - 0.55, 0.95), 0.06, 0.06, "timber", sides=7, segments=1)
    b.post((x - 0.8, y + 0.55, 0.95), (x + 0.8, y + 0.55, 0.95), 0.07, 0.07, "timber", sides=7, segments=1)
    b.post((x - 0.72, y - 0.52, 0.62), (x + 0.72, y - 0.52, 0.62), 0.12, 0.12, "indigo", sides=10, segments=1)
    b.box((x, y - 0.25, 0.96), (1.4, 0.55, 0.012), "indigo")
    b.box((x, y + 0.25, 0.96), (1.4, 0.55, 0.008), "linen")
    b.beam((x - 0.78, y, 1.62), (x + 0.78, y, 1.62), 0.035)
    if b.close:
        for i in range(12):
            xx = x - 0.66 + i * 0.12
            b.beam((xx, y, 0.97), (xx, y, 1.6), 0.006, "linen")


def spinning_wheel(b, x, y):
    b.box((x, y, 0.48), (0.9, 0.22, 0.08), "timber")
    for dx in (-0.35, 0.35):
        b.beam((x + dx, y, 0), (x + dx, y, 0.48), 0.035)
    r = 0.42
    n = 14 if b.close else 9
    ring = [(x - 0.12 + r * cos(tau * i / n), y, 0.98 + r * sin(tau * i / n)) for i in range(n + 1)]
    for a, c in zip(ring, ring[1:]):
        b.beam(a, c, 0.022)
    if b.middle:
        for i in range(0, n, 2):
            b.beam((x - 0.12, y, 0.98), ring[i], 0.01)
    b.beam((x - 0.12, y, 0.48), (x - 0.12, y, 0.98), 0.03)
    b.turned(x + 0.36, y, 0.62, [(0, 0.05), (0.24, 0.05), (0.3, 0.02)], "linen", 8)


def sheaf(b, x, y, h=1.1):
    b.turned(x, y, 0, [(0, 0.22), (0.4 * h, 0.12), (0.62 * h, 0.15), (h, 0.24), (h + 0.06, 0.05)], "thatch", 9)
    if b.middle:
        b.turned(x, y, 0.38 * h, [(0, 0.13), (0.06, 0.13)], "rope", 9)


def _rope_brake(b):
    """A wood and bronze capstan beside the tension line."""
    x, y, z = 2.66, -0.14, 1.24
    for dx in (-0.19, 0.19):
        b.beam((x + dx, y + 0.15, 0.06), (x + dx, y + 0.15, z), 0.058)
    b.box((x, y + 0.13, z), (0.48, 0.18, 0.15), "timber")
    sides = 10 if b.middle else 6
    b.post((x, y + 0.08, z), (x, y - 0.15, z), 0.242, 0.242,
           "bronze", sides=sides, segments=1)
    if b.middle:
        b.post((x, y - 0.15, z), (x, y - 0.185, z), 0.166, 0.164,
               "timber", sides=sides, segments=1)
        b.beam((x, y - 0.20, z), (x + 0.22, y - 0.20, z + 0.20), 0.029, "iron")
        b.post((x + 0.22, y - 0.20, z + 0.20), (x + 0.22, y - 0.36, z + 0.20),
               0.041, 0.035, "timber", sides=6, segments=1)


def fiber_workshop(b):
    # A loom house open to the yard, a spinning wheel, a rope walk and drying fiber sheaves.
    plinth(b, 6.5, 4.5, "planks")
    for x in (-2.95, -0.25):
        b.footing(x, 0.15, 2.75)
        b.footing(x, 2.0, 2.95)
    b.canopy(-1.6, 1.08, 3.2, 2.35, 2.75, 0.62, ["linen", "indigo", "linen"], angle=0.18)
    loom(b, -1.75, 1.2)
    spinning_wheel(b, 0.35, 1.55)
    # Rope walk along the yard: posts with hooks and a laid rope under tension.
    for x in (0.6, 2.95):
        b.beam((x, -0.15, 0), (x, -0.15, 1.15), 0.06)
        b.beam((x, -0.3, 1.1), (x, 0.0, 1.1), 0.035)
    b.path([(0.62, -0.15, 1.05), (1.4, -0.15, 0.99), (2.2, -0.15, 0.99), (2.93, -0.15, 1.05)], 0.03, "rope")
    if b.middle:
        b.path([(0.62, -0.05, 1.08), (1.8, -0.05, 1.0), (2.93, -0.05, 1.08)], 0.018, "linen")
    # Fiber sheaves drying, baskets of spun yarn and bolts of cloth ready for sale.
    for i, (x, y) in enumerate(((2.1, 1.6), (2.65, 1.85), (2.95, 1.25), (2.35, 1.1))):
        if i < 3 or b.middle:
            sheaf(b, x, y, 1.0 + 0.15 * (i % 2))
    b.vessel(0.25, 0.55, 0, 0.27, 0.36, "rope")
    b.vessel(-0.35, 0.65, 0, 0.24, 0.32, "rope")
    for i, material in enumerate(("linen", "indigo", "madder", "ochre")):
        if i < 3 or b.middle:
            b.post((1.2, -1.15 + i * 0.05, 0.13 + i * 0.25), (2.3, -1.15 + i * 0.05, 0.13 + i * 0.25), 0.12, 0.12,
                   material, sides=10 if b.close else 6, segments=1)
    b.box((1.75, -1.15, 0.04), (1.3, 0.5, 0.08), "planks")
    _rope_brake(b)
    # A striped hanging sample identifies the loom house from the street.
    b.box((-1.61, -0.06, 2.57), (1.25, 0.11, 0.29), "timber")
    for i, material in enumerate(("indigo", "linen", "madder")):
        b.box((-1.96 + 0.35 * i, -0.127, 2.57), (0.29, 0.025, 0.17), material)
    counter(b, -1.55, -1.55, 1.5, "indigo")
    lamp_post(b, -3.05, -1.75, 2.1)
    b.lantern(-0.25, -0.05, 2.05)
