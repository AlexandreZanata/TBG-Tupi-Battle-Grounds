"""Distinct shelter and working equipment for weapon, metal and saddle artisans."""

from math import cos, sin, tau


def bow(b, x, y, z, s=1):
    points = [
        (x + s * 0.70 * t, y, z + s * (0.43 * (1 - t * t) + 0.07 * (t**4))) for t in (-1, -0.65, 0, 0.65, 1)
    ]
    b.path(points, [0.022, 0.041, 0.052, 0.041, 0.022], "bone")
    b.beam(points[0], points[-1], 0.013, "rope")


def _pressure_gauge(b, x, y, z):
    """Enamel dial on an oxidized brass housing, readable without a scene light."""
    for radius, front, mat in ((0.27, y, "bronze"), (0.20, y - 0.055, "linen")):
        b.post((x, front + 0.06, z), (x, front, z), radius, radius,
               mat, sides=12 if b.middle else 8, segments=1)
    b.beam((x, y - 0.064, z), (x + 0.081, y - 0.064, z + 0.105), 0.019, "madder")
    if b.middle:
        for i in range(7):
            angle = tau * (i - 1) / 9
            tick = (x + 0.16 * cos(angle), y - 0.062, z + 0.16 * sin(angle))
            b.box(tick, (0.022, 0.018, 0.027), "pitch")


def workshop(b):
    b.frame(0, 0.29, 5.80, 2.58, 2.75, 3.27)
    # A single-sided, slatted rain roof leaves the weapon display exposed.
    b.fabric(
        [
            ((-3.26, -1.63, 2.83), (3.26, -1.63, 2.83)),
            ((-3.26, -0.57, 2.97), (3.26, -0.57, 2.97)),
            ((-3.26, 1.92, 3.46), (3.26, 1.92, 3.46)),
        ],
        "planks",
        0.15,
    )
    for x in (-2.75, 0, 2.75):
        b.beam((x, -1.7, 2.88), (x, 1.91, 3.48), 0.066, "bronze")
    # Board-and-batten false front above the open gunmaker's bench.
    b.prism([(-2.88, 2.83), (2.88, 2.83), (2.88, 3.35), (1.90, 3.35),
             (1.43, 3.76), (-1.43, 3.76), (-1.90, 3.35), (-2.88, 3.35)],
            -1.65, -1.49, "timber")
    b.box((0, -1.65, 3.53), (2.72, 0.065, 0.26), "madder")
    if b.middle:
        for x in (-2.46, -1.84, -1.23, -0.62, 0.62, 1.23, 1.84, 2.46):
            b.box((x, -1.67, 3.08), (0.042, 0.055, 0.38), "bronze")
        bow(b, 0, -1.71, 3.50, 0.49)
    b.board(-0.49, 1.07, 1.76, 3.78, 1.62, "leather")
    for i in range(2 if b.middle else 1):
        bow(b, -0.68, 0.94, 1.37 + i * 0.54, 1.26 - i * 0.17)
    b.table(-0.59, -0.99, 3.68, 1.02)
    b.beam((-1.71, -0.83, 0.99), (-0.04, -0.83, 1.03), 0.062, "timber")
    bow(b, -0.81, -0.98, 0.99, 0.60)
    for x in (1.72, 2.61):
        b.beam((x, 0.63, 0.035), (x, 0.63, 1.95), 0.10)
    for z in (0.54, 1.43):
        b.box((2.17, 0.61, z), (1.21, 0.21, 0.1), "timber")
    for i in range(3 if b.middle else 2):
        x = 1.65 + i * 0.36
        b.beam((x - 0.08, 0.61, 0.16), (x + 0.08, 0.54, 2.05), 0.05, "timber")
        b.prism([(x - 0.04, 2.03), (x + 0.18, 2.03), (x + 0.18, 2.38)], 0.49, 0.57, "iron")
    if b.middle:
        b.crate((-2.60, 0.26, 0.32), (0.74, 0.7, 0.64))
        b.lantern(2.68, -1.28, 2.08)


def forge(b):
    # A stepped masonry kiln with an exposed glowing horseshoe and forged chimney hoops.
    x, y = -1.53, 0.21
    b.turned(
        x,
        y,
        0,
        [
            (0.01, 1.18),
            (0.29, 1.21),
            (0.98, 1.07),
            (1.67, 0.89),
            (2.17, 0.62),
            (2.39, 0.48),
            (3.98, 0.44),
            (4.10, 0.49),
        ],
        "stone",
        12,
    )
    b.turned(x, y, 3.95, [(0, 0.49), (0.09, 0.51), (0.27, 0.47)], "iron", 12)
    for z in (1.64, 2.33, 3.51):
        b.turned(x, y, z, [(0, 0.92 if z < 2 else 0.51), (0.10, 0.89 if z < 2 else 0.51)], "bronze", 12)
    points = [
        (x - 0.73, -0.72, 0.28),
        (x - 0.72, -0.72, 0.93),
        (x - 0.49, -0.72, 1.36),
        (x, -0.72, 1.53),
        (x + 0.49, -0.72, 1.36),
        (x + 0.72, -0.72, 0.93),
        (x + 0.73, -0.72, 0.28),
    ]
    b.path(points, 0.14, "slate")
    profile = [
        (x - 0.56, 0.32),
        (x + 0.56, 0.32),
        (x + 0.54, 0.90),
        (x + 0.37, 1.17),
        (x, 1.29),
        (x - 0.37, 1.17),
        (x - 0.54, 0.9),
    ]
    b.prism(profile, -0.91, -0.82, "pitch")
    for i in range(4 if b.middle else 2):
        xx = x - 0.36 + i * (0.23 if b.middle else 0.54)
        b.crystal(xx, -0.933, 0.35, 0.105, 0.27 + (i % 2) * 0.19, "amber")
    # Copper return loop and sand-cast valve on the forge's cold side.
    b.path([(x + 0.40, -0.05, 2.52), (-0.58, -0.13, 2.52),
            (-0.53, -0.52, 2.39), (-0.53, -0.61, 1.79),
            (-0.57, -0.41, 1.53), (x + 0.70, -0.20, 1.53)],
           [0.08, 0.08, 0.07, 0.07, 0.065, 0.065], "patina")
    b.box((-0.53, -0.62, 2.12), (0.24, 0.24, 0.31), "bronze")
    _pressure_gauge(b, -0.53, -0.78, 2.16)
    b.footing(0.36, 1.39, 2.64)
    b.footing(2.91, 0.90, 2.53)
    b.canopy(1.65, 0.80, 3.40, 2.90, 2.58, 0.44, ["iron", "patina", "iron"])
    b.table(1.74, 0.30, 2.57, 0.8)
    b.turned(0.95, -1.28, 0, [(0, 0.48), (0.62, 0.38), (0.69, 0.41)], "timber", 9)
    b.prism(
        [
            (0.28, 0.97),
            (0.68, 0.81),
            (0.80, 0.74),
            (1.18, 0.74),
            (1.25, 0.88),
            (1.63, 0.94),
            (1.63, 1.10),
            (0.69, 1.09),
            (0.46, 1.04),
        ],
        -1.49,
        -1.06,
        "iron",
    )
    if b.middle:
        for i in range(4):
            b.box(
                (1.18 + 0.35 * i, 0.23, 0.965),
                (0.27, 0.40, 0.12),
                "bronze" if i % 2 else "iron",
                taper_top=0.81,
            )
        b.barrel((2.80, -1.15, 0.43), 0.38, 0.86)
        b.beam((1.41, -1.21, 0.86), (1.84, -1.22, 0.68), 0.035)
        b.box((1.41, -1.21, 0.89), (0.19, 0.20, 0.14), "iron")


def saddle(b, x, y, z, s=1):
    for j in range(2):
        yy = y + (j - 0.5) * 0.38 * s
        pts = [
            (x + s * xx, yy, z + s * zz)
            for xx, zz in (
                (-0.59, 0.12),
                (-0.47, 0.40),
                (-0.24, 0.44),
                (0, 0.27),
                (0.24, 0.27),
                (0.46, 0.52),
                (0.59, 0.55),
            )
        ]
        b.path(pts, 0.112 * s, "leather")
    b.turned(x, y, z + 0.24 * s, [(0, 0.49 * s), (0.11 * s, 0.49 * s)], "leather", 10, 0.59)
    for dx in (-0.34, 0.34):
        b.path(
            [
                (x + dx * s, y - 0.17 * s, z + 0.30 * s),
                (x + dx * s, y - 0.39 * s, z - 0.12 * s),
                (x + (dx + 0.17) * s, y - 0.37 * s, z - 0.14 * s),
            ],
            0.034 * s,
            "bronze",
        )


def artisan(b):
    # Hide stretched on bowed poles, with a freestanding armour-form at the street edge.
    for y in (-1.08, 1.48):
        b.path(
            [
                (-2.98, y, 0.05),
                (-2.80, y, 2.10),
                (-2.25, y, 3.14),
                (-0.74, y, 3.66),
                (1.02, y, 3.52),
                (2.55, y, 2.62),
                (3.0, y, 0.06),
            ],
            [0.14, 0.13, 0.11, 0.11, 0.105, 0.13, 0.14],
            "timber",
        )
    for i, mat in enumerate(("ochre", "leather", "madder", "leather", "ochre")):
        a = -3.06 + i * 1.22
        b0 = a + 1.20

        def z(x):
            return 3.61 - 0.117 * (x + 0.22) ** 2

        b.fabric(
            [
                ((a, y, z(a) + 0.11 * cos(y * 1.8)), (b0, y, z(b0) + 0.11 * cos(y * 1.8)))
                for y in (-1.41, -0.27, 1.74)
            ],
            mat,
        )
    b.table(-0.70, -0.56, 2.59, 1.12)
    saddle(b, -0.80, -0.59, 1.03, 1.16)
    b.footing(1.86, -0.99, 1.61)
    b.turned(1.86, -0.99, 1.18, [(0, 0.24), (0.24, 0.56), (0.57, 0.68), (0.73, 0.46)], "leather", 10, 0.61)
    for i in range(4 if b.middle else 2):
        x = 1.43 + i * (0.28 if b.middle else 0.74)
        b.prism(
            [(x - 0.14, 1.65), (x + 0.16, 1.65), (x + 0.13, 1.37), (x, 1.29), (x - 0.11, 1.37)],
            -1.37,
            -1.29,
            "bronze",
        )
    if b.middle:
        b.board(-1.66, 1.27, 1.57, 1.93, 1.26, "leather")
        for i in range(3):
            b.rope_wrap((-0.95 + i * 0.26, 1.11, 1.72), (0, 1, 0), 0.125, 0.06, 1, 0.028)
    # A rope-and-brass hoist keeps the heavy saddle above the public counter.
    b.beam((-1.9, 0.85, 3.03), (-0.83, 0.34, 3.02), 0.078, "timber")
    b.post((-0.83, 0.41, 2.87), (-0.83, 0.23, 2.87), 0.14, 0.14,
           "bronze", sides=10, segments=1)
    b.beam((-0.83, 0.22, 2.88), (-0.83, 0.22, 2.18), 0.021, "rope")
    b.path([(-0.83, 0.22, 2.23), (-0.83, 0.22, 2.11),
            (-0.72, 0.22, 2.08), (-0.68, 0.23, 2.16)], 0.024, "iron")
