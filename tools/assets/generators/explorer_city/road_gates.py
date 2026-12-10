"""Build the city's two open timber road gates around the mounted travel envelope."""

from mathutils import Euler

from .ranch import pyramid


TOWER_X = 7.95
DECK_Z = 8.76


def east(shop):
    """The forest road's steep-roofed ranger watch, marked in indigo and weathered bronze."""
    gate(shop, "indigo", "patina", hipped=True)


def west(shop):
    """The beginner road's low telegraph house, marked with red panels and brass."""
    gate(shop, "madder", "bronze", hipped=False)


def gate(shop, paint, metal, hipped):
    for x in (-TOWER_X, TOWER_X):
        watchtower(shop, x, paint, metal, hipped)
    catwalk(shop, paint, metal)
    if hipped:
        shop.box((0.0, -0.30, 9.76), (0.20, 0.20, 1.44), "pitch")
        lantern(shop, 0.0, -0.30, 10.43, metal)
    else:
        signal_mast(shop, TOWER_X, metal)


def watchtower(shop, x, paint, metal, hipped):
    shop.box((x, 0.0, 0.45), (2.75, 3.04, 1.62), "stone", taper_top=0.94)
    shop.box((x, 0.0, 1.23), (2.78, 3.10, 0.27), "slate")
    shop.box((x, 0.0, 4.86), (2.32, 2.58, 7.19), "planks", v_scale=3.0)
    for side in (-1, 1):
        for offset in (-1, 1):
            shop.box((x + offset * 1.17, side * 1.30, 4.78), (0.25, 0.29, 7.39), "timber")
        y = side * 1.46
        for z in (1.64, 4.88, 8.34):
            shop.box((x, y, z), (2.72, 0.27, 0.24), "timber")
        shop.box((x, y, 5.83), (1.73, 0.17, 1.10), paint)
        shop.box((x, y + side * 0.11, 5.83), (1.15, 0.06, 0.40), "pitch")
        for dx in (-0.43, 0.0, 0.43):
            shop.box((x + dx, y + side * 0.15, 5.83), (0.05, 0.07, 0.45), metal)
        lantern(shop, x, side * 1.63, 3.42, metal)
        if shop.middle:
            for brace in (-1, 1):
                shop.box(
                    (x, y, 3.06), (0.13, 0.16, 2.93), "pitch",
                    rot=Euler((0, brace * 0.66, 0)),
                )
            shop.box((x, y + side * 0.12, 3.06), (0.32, 0.07, 0.32), metal)
    shop.box((x, 0, 8.64), (2.90, 3.22, 0.26), "timber")
    shop.box((x, 0, 10.34), (2.80, 3.08, 0.23), "timber")
    for side in (-1, 1):
        for dx in (-1.19, 1.19):
            shop.box((x + dx, side * 1.27, 9.50), (0.16, 0.18, 1.68), "timber")
        shop.box((x, side * 1.32, 9.14), (2.62, 0.16, 0.24), paint)
        if shop.middle:
            for dx in (-0.77, 0.0, 0.77):
                shop.box((x + dx, side * 1.34, 9.30), (0.08, 0.10, 0.57), "pitch")
    if hipped:
        pyramid(shop, x, 0, 10.38, 1.71, 1.65, "slate")
        shop.turned(x, 0, 11.86, [(0, 0.18), (0.24, 0.1), (0.44, 0.04)], metal, 8)
    else:
        shop.prism_x([(-1.75, 10.34), (1.75, 10.91), (1.75, 11.08), (-1.75, 10.51)],
                     x - 1.64, x + 1.64, "slate")
        shop.box((x, -1.65, 10.47), (3.43, 0.23, 0.24), paint)
        shop.box((x, 1.65, 11.0), (3.43, 0.23, 0.24), paint)


def catwalk(shop, paint, metal):
    # The lowest central surface is 8.54 m above the center of the trail.
    shop.box((0, 0, DECK_Z), (14.0, 1.94, 0.44), "timber")
    shop.box((0, 0, 9.01), (14.2, 2.04, 0.12), "planks", u_scale=3.0)
    for side in (-1, 1):
        y = side * 0.91
        shop.box((0, y, 9.86), (13.60, 0.15, 0.16), "pitch")
        for x in (-6.6, -4.35, -2.24, 2.24, 4.35, 6.6):
            shop.box((x, y, 9.42), (0.17, 0.18, 0.95), "timber")
            if shop.middle:
                shop.box((x, y + side * 0.095, 9.83), (0.24, 0.06, 0.18), metal)
        for x in (-5.46, -3.26, 3.26, 5.46):
            slant = 1.18 if x < 0 else -1.18
            shop.box((x, y, 9.46), (0.09, 0.12, 1.98), "pitch", rot=Euler((0, slant, 0)))
        shop.box((0, side * 0.98, 9.50), (4.26, 0.21, 0.99), "timber")
        shop.box((0, side * 1.10, 9.50), (3.91, 0.08, 0.78), "pitch")
        for z in (9.10, 9.92):
            shop.box((0, side * 1.13, z), (4.29, 0.08, 0.11), paint)
        for x in (-1.72, 1.72):
            shop.box((x, side * 1.15, 9.50), (0.28, 0.07, 0.28),
                     metal, rot=Euler((0, 0.7854, 0)))


def lantern(shop, x, y, z, metal):
    shop.turned(x, y, z, [(0, 0.22), (0.10, 0.22), (0.16, 0.15)], "pitch", 8)
    shop.turned(x, y, z + 0.13, [(0, 0.16), (0.39, 0.16)], "amber", 8)
    shop.turned(x, y, z + 0.51, [(0, 0.21), (0.09, 0.23), (0.20, 0.07)], metal, 8)
    if shop.middle:
        for dx in (-0.145, 0.145):
            for dy in (-0.068, 0.068):
                shop.box((x + dx, y + dy, z + 0.32), (0.028, 0.03, 0.41), "pitch")


def signal_mast(shop, x, metal):
    shop.beam((x, 0, 10.75), (x, 0, 12.42), 0.085, "pitch")
    for z, width in ((11.44, 0.97), (12.04, 1.67)):
        shop.box((x, 0, z), (width, 0.11, 0.13), "pitch")
        for offset in (-0.43, 0.43):
            shop.turned(x + width * offset, 0, z, [(0, 0.09), (0.29, 0.06)], metal, 8)
