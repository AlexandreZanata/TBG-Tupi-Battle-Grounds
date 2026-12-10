"""Open twin markets, the medicine garden and the farm's working crop beds."""

from math import cos, sin, tau


def scales(b, x, y, z):
    b.turned(x, y, z, [(0, 0.27), (0.09, 0.22), (0.14, 0.1)], "bronze")
    b.beam((x, y, z + 0.09), (x, y, z + 0.95), 0.045, "bronze")
    b.beam((x - 0.56, y, z + 0.82), (x + 0.56, y, z + 0.93), 0.038, "bronze")
    for i in (-1, 1):
        h = z + 0.36 + i * 0.054
        for s in (-1, 1):
            b.beam((x + i * 0.49 + s * 0.19, y, h), (x + i * 0.49, y, z + 0.85 + i * 0.05), 0.014, "rope")
        b.turned(x + i * 0.49, y, h - 0.07, [(0, 0.055), (0.08, 0.21), (0.105, 0.22)], "bronze", 10)


def market(b):
    for x, w, high, color in ((-1.64, 3.42, 2.51, "madder"), (1.80, 3.04, 2.87, "teal")):
        b.frame(x, 0.18, w - 0.64, 2.47, high, high + 0.02)
        b.canopy(x, 0.09, w, 3.52, high + 0.13, 0.58, [color, "linen", color, "linen", color])
        b.table(x, -0.82, w - 0.50, 0.82)
        b.box((x, -1.16, 0.58), (w - 0.71, 0.095, 0.61), color)
    # Dual trading bays share a small raised signal rail and sealed delivery tags.
    b.beam((-0.55, 1.22, 2.79), (0.60, 1.22, 2.93), 0.054, "iron")
    for x, z in ((-0.39, 2.81), (0.44, 2.89)):
        b.turned(x, 1.22, z, [(0.0, 0.045), (0.08, 0.088), (0.12, 0.052), (0.16, 0.072)],
                 "bluepot", 8)
    if b.middle:
        b.board(-2.47, -1.22, 1.68, 0.70, 0.48, "timber", notes=True)
    scales(b, -1.61, -0.84, 0.91)
    for x, y, r in ((0.79, -0.80, 0.24), (1.44, -0.84, 0.23), (2.10, -0.79, 0.29), (2.55, -1.48, 0.36)):
        z = 0.91 if y > -1 else 0
        b.vessel(x, y, z, r, r * 1.14, "rope")
        if b.middle:
            for i in range(4):
                a = i * tau / 4
                b.turned(
                    x + r * 0.43 * cos(a),
                    y + r * 0.43 * sin(a),
                    z + r * 0.96,
                    [(0, r * 0.18), (0.08, r * 0.31), (0.14, r * 0.06)],
                    "leaflight" if x < 1.9 else "ochre",
                    7,
                )
    if b.middle:
        for i in range(3):
            b.banner(-2.72 + i * 0.45, 0.82, 2.41, 0.37, 0.83, ("leather", "bone", "linen")[i])
        for i in range(3):
            b.beam((2.00, 0.71, 0.19 + i * 0.15), (2.98, 0.78, 0.19 + i * 0.15), 0.09)
        b.crate((-2.74, -1.46, 0.32), (0.76, 0.65, 0.63))


def player_market(b):
    # A roofed octagonal exchange rotunda and a standing auctions board.
    x, y, rx, ry = 0, 0.20, 3.45, 2.26

    def ring(rx, ry, z):
        return [(x + rx * cos(tau * (i + 0.5) / 8), y + ry * sin(tau * (i + 0.5) / 8), z) for i in range(8)]

    b.tube(
        [
            ring(rx, ry, 2.71),
            ring(rx + 0.025, ry + 0.03, 2.82),
            ring(2.15, 1.42, 3.52),
            ring(0.79, 0.55, 3.68),
            ring(0.57, 0.39, 3.93),
        ],
        "patina",
    )
    # Overlapping copper cassettes meet at proud hammered-bronze standing seams.
    lip = ring(rx, ry, 2.73)
    shoulder = ring(2.15, 1.42, 3.54)
    crown = ring(0.79, 0.55, 3.70)
    for i in range(8):
        b.beam(lip[i], lip[(i + 1) % 8], 0.038, "bronze")
        b.path([lip[i], shoulder[i], crown[i]], [0.041, 0.047, 0.039], "bronze")
        if b.close:
            for t in (0.27, 0.68):
                a, c = lip[i], shoulder[i]
                xx = a[0] * (1 - t) + c[0] * t
                yy = a[1] * (1 - t) + c[1] * t
                zz = a[2] * (1 - t) + c[2] * t
                b.turned(xx, yy, zz, [(0, 0.063), (0.038, 0.047)], "bronze", 7)
    for i in range(0, 8, 2):
        xx, yy, _ = ring(rx - 0.32, ry - 0.2, 2.77)[i]
        b.footing(xx, yy, 2.82)
    b.turned(0, y, 3.89, [(0, 0.62), (0.13, 0.66), (0.47, 0.50), (0.54, 0.56)], "bronze", 8, 0.70)
    b.turned(0, y, 4.42, [(0, 0.72), (0.1, 0.76), (0.5, 0.055)], "patina", 8, 0.70)
    # Amber exchange lamps sit beneath the copper rotunda's crown.
    for x, y in ((-0.55, -0.35), (0.55, -0.35), (-0.55, 0.71), (0.55, 0.71)):
        b.lantern(x, y, 2.90)
    for px in (-1.62, 1.62):
        b.table(px, -0.83, 1.79, 0.70)
        b.box((px, -1.12, 0.60), (1.53, 0.12, 0.58), "indigo")
    b.board(0, 0.46, 1.76, 2.55, 1.32, notes=True)
    if b.middle:
        for i in range(4 if b.close else 2):
            x = -2.55 * 0.34 + (i % 3) * 2.55 * 0.32
            z = 1.76 + (1 if i % 2 else -1) * 0.08
            for j in range(3):
                b.box(
                    (x - 0.033 * j, 0.37, z + 0.12 - j * 0.11), (0.29 - j * 0.043, 0.014, 0.026), "leather"
                )
            b.post(
                (x + 0.16, 0.37, z - 0.18),
                (x + 0.16, 0.35, z - 0.18),
                0.045,
                0.044,
                "madder",
                sides=7,
                segments=1,
            )

    b.beam((-1.16, 0.49, 0.05), (-1.16, 0.49, 2.49), 0.10)
    b.beam((1.16, 0.49, 0.05), (1.16, 0.49, 2.49), 0.10)
    if b.middle:
        for i in (-1, 1):
            b.crate((2.48 * i, 0.42, 0.30), (0.78, 0.75, 0.60), yaw=i * 0.13)
            b.crate((2.53 * i, 0.45, 0.76), (0.53, 0.48, 0.37), yaw=-i * 0.08)
            b.lantern(i * 2.3, -1.30, 2.07)


def apothecary(b):
    # Asymmetric botanical workroom under a fan of broad, overlapping palm blades.
    b.frame(0.37, 0.24, 4.76, 2.72, 2.67, 3.23)
    for i in range((9, 7, 5)[b.lod]):
        count = (9, 7, 5)[b.lod]
        x = -2.70 + i * 5.65 / (count - 1)
        b.leaf(
            x, 0.65, 3.38, -1.48, 2.91, (0.55, 0.65, 0.81)[b.lod], -0.76, "leaf" if i % 3 else "leaflight"
        )
        b.leaf(
            x, 0.69, 3.38, 1.54, 1.61, (0.50, 0.63, 0.76)[b.lod], -0.48, "leaflight" if i % 3 else "leaf"
        )
    b.beam((-2.79, 0.65, 3.42), (3.38, 0.65, 3.42), 0.11)
    b.table(0.56, -0.94, 4.04, 0.85)
    for z in (0.83, 1.62):
        b.box((0.83, 1.15, z), (3.42, 0.48, 0.11), "planks")
        for i in range((6, 4, 2)[b.lod]):
            x = -0.53 + i * (0.56, 0.78, 1.8)[b.lod]
            b.vessel(
                x,
                1.1,
                z + 0.07,
                0.13 + (i % 2) * 0.04,
                0.29 + (i % 3) * 0.06,
                ("bluepot", "pot", "ochre")[i % 3],
            )
    b.vessel(0.28, -0.95, 0.91, 0.28, 0.25, "slate")
    b.beam((0.26, -0.95, 1.04), (0.53, -0.92, 1.44), 0.055, "bone")
    # A copper still and cooling coil stay on the bench, behind the mortar.
    if b.middle:
        b.turned(1.71, -0.76, 0.91, [(0.0, 0.25), (0.10, 0.31), (0.48, 0.27),
                                    (0.56, 0.17), (0.70, 0.10)], "bronze", 12)
        b.path([(1.71, -0.76, 1.61), (1.72, -0.77, 1.79), (2.02, -0.85, 1.76),
                (2.18, -0.93, 1.62), (2.18, -0.93, 1.28)], 0.037, "patina")
        b.vessel(2.18, -0.93, 0.91, 0.17, 0.35, "bluepot")
        for i in range(3):
            b.turned(2.18, -0.93, 1.33 + 0.075 * i, [(0.0, 0.098), (0.039, 0.092)], "bronze", 8)
    planters = ((-2.6, -1.19, 1.15), (2.72, -1.30, 0.88), (-2.13, 0.09, 0.82))
    for x, y, s in planters[: 3 if b.middle else 2]:
        b.vessel(x, y, 0, 0.36 * s, 0.56 * s, "pot")
        b.foliage(x, y, 0.50 * s, s)
    if b.close:
        for i in range(5):
            x = -1.0 + i * 0.45
            b.beam((x, 0.88, 2.65), (x + 0.03, 0.88, 2.31), 0.023, "rope")
            b.leaf(x, 0.88, 2.31, i * 1.35, 0.24, 0.08, -0.35, "leaflight")


def farm(b):
    for x in (-1.92, 0.31):
        for side in (-1, 1):
            b.box((x, side * 0.76, 0.16), (1.90, 0.105, 0.30), "planks")
            b.box((x + side * 0.89, 0, 0.16), (0.10, 1.44, 0.30), "planks")
        b.box((x, 0, 0.11), (1.71, 1.40, 0.19), "pitch")
        for i in range(3 if b.middle else 2):
            for j in range(2):
                b.foliage(x - 0.54 + i * (0.53 if b.middle else 1.04), -0.38 + j * 0.76, 0.19, 0.49)
    b.barrel((2.09, 0.67, 0.55), 0.44, 1.10)
    b.vessel(2.37, -0.73, 0, 0.39, 0.52, "rope")
    b.beam((2.82, 0.52, 0.05), (2.56, 0.37, 1.65), 0.047)
    b.prism([(2.39, 1.62), (2.65, 1.64), (2.63, 1.89), (2.47, 1.96)], 0.29, 0.39, "iron")
