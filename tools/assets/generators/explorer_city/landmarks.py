"""Fossil reconstruction, ceremonial bronze orrery, training lane and plaza furniture."""

from math import cos, pi, sin, tau


def hoop(b, x, y, z, r, tilt, mat, thick):
    # Elliptical metal ring in a vertical plane; the axis turn gives the orrery depth.
    n = (20, 16, 12)[b.lod]
    sides = 6 if b.close else 4
    rings = []
    for k in range(n):
        a = tau * k / n
        rings.append(
            [
                (
                    x
                    + (r + thick * cos(tau * j / sides)) * cos(a) * cos(tilt)
                    - thick * sin(tau * j / sides) * sin(tilt),
                    y
                    + (r + thick * cos(tau * j / sides)) * cos(a) * sin(tilt)
                    + thick * sin(tau * j / sides) * cos(tilt),
                    z + (r + thick * cos(tau * j / sides)) * sin(a),
                )
                for j in range(sides)
            ]
        )
    b.tube(rings, mat, closed_loop=True)


def training(b):
    for x in (-2.35, 0.12):
        b.beam((x, 0.73, 0.02), (x, 0.69, 2.15), 0.13)
        b.beam((x + 0.50, 1.36, 0.02), (x, 0.69, 1.62), 0.10)
        for radius, depth, mat in (
            (0.83, 0, "thatch"),
            (0.62, -0.09, "madder"),
            (0.44, -0.13, "linen"),
            (0.25, -0.17, "madder"),
            (0.105, -0.21, "ochre"),
        ):
            y = 0.59 + depth
            b.post(
                (x, y + 0.08, 1.57),
                (x, y - 0.05, 1.57),
                radius,
                radius * 0.995,
                mat,
                sides=14 - 2 * b.lod,
                segments=1,
            )
    x = 2.59
    b.beam((x, 0.63, 0.015), (x, 0.63, 2.30), 0.11)
    b.beam((x - 0.66, 0.63, 1.51), (x + 0.66, 0.63, 1.51), 0.12, "thatch")
    b.turned(x, 0.62, 0.84, [(0, 0.17), (0.21, 0.29), (0.71, 0.37), (0.93, 0.20)], "thatch", 10, 0.67)
    b.turned(x, 0.62, 1.79, [(0, 0.14), (0.13, 0.21), (0.33, 0.19), (0.39, 0.13)], "linen", 9, 0.84)
    if b.middle:
        for z in (1.03, 1.54):
            b.turned(x, 0.62, z, [(0, 0.32), (0.07, 0.33)], "rope", 9, 0.74)
        b.table(-2.64, -1.38, 1.28, 0.67, 0.68)
    for i in range(3):
        b.box((0.34, -0.64 - i * 0.42, 0.014), (0.53 + i * 0.23, 0.11, 0.028), "bone")
    for x in (-3.30, 3.30):
        b.beam((x, -0.27, 0.02), (x, -0.27, 1.02), 0.095)
        b.beam((x, 1.69, 0.02), (x, 1.69, 1.02), 0.095)
        b.beam((x, -0.3, 0.75), (x, 1.74, 0.75), 0.074)


def museum(b):
    # Reconstructed fossil runs lengthwise across the open stone gallery.
    b.box((0, 0.49, 0.14), (6.38, 1.78, 0.27), "stone")
    for x in (-2.11, 1.1):
        b.beam((x, 0.47, 0.26), (x, 0.47, 1.91), 0.071, "bronze")
    spine = [
        (-3.12, 0.50, 1.45),
        (-2.59, 0.51, 1.70),
        (-1.94, 0.51, 2.03),
        (-1.23, 0.51, 2.17),
        (-0.43, 0.51, 2.19),
        (0.34, 0.51, 2.22),
        (1.16, 0.51, 2.40),
        (1.74, 0.51, 2.67),
        (2.08, 0.51, 2.85),
    ]
    b.path(spine, [0.037, 0.072, 0.106, 0.12, 0.13, 0.127, 0.113, 0.096, 0.081], "bone")
    for i in range(8 if b.close else 5 if b.middle else 3):
        count = 8 if b.close else 5 if b.middle else 3
        x = -1.64 + 2.38 * i / (count - 1)
        r = 0.47 + 0.32 * sin(pi * (i + 0.5) / count)
        for s in (-1, 1):
            b.path(
                [
                    (x, 0.50, 2.15),
                    (x - 0.08, 0.50 + s * r * 0.54, 2.07),
                    (x - 0.12, 0.50 + s * r * 0.86, 1.75),
                    (x + 0.06, 0.50 + s * r * 0.91, 1.48),
                    (x + 0.27, 0.50 + s * r * 0.56, 1.18),
                ],
                [0.069, 0.061, 0.053, 0.041, 0.026],
                "bone",
            )
    # Sculpted elongated skull, orbital opening visible against its dark display mount.
    b.prism(
        [
            (1.96, 2.80),
            (2.07, 3.06),
            (2.32, 3.10),
            (2.58, 2.97),
            (3.04, 2.92),
            (3.08, 2.76),
            (2.68, 2.71),
            (2.37, 2.75),
            (2.15, 2.66),
        ],
        0.31,
        0.73,
        "bone",
    )
    b.prism([(2.17, 2.88), (2.22, 3.01), (2.35, 3.00), (2.39, 2.90), (2.28, 2.85)], 0.286, 0.320, "pitch")
    if b.middle:
        b.path([(2.15, 0.43, 2.69), (2.38, 0.43, 2.54), (3.05, 0.43, 2.65)], [0.06, 0.069, 0.031], "bone")
        for i in range(6):
            x = 2.49 + i * 0.095
            b.prism([(x, 2.75), (x + 0.045, 2.75), (x + 0.025, 2.65)], 0.324, 0.38, "bone")
    for x in (-2.83, 2.76):
        b.table(x, -1.02, 0.97, 0.72, 0.72)
        b.board(x, -1.03, 0.93, 0.60, 0.34, "linen")
    for x in (-3.10, 3.10):
        b.footing(x, 1.61, 3.40)
    b.fabric(
        [
            ((-3.51, 1.88, 3.52), (3.51, 1.88, 3.52)),
            ((-3.51, 1.29, 3.84), (3.51, 1.29, 3.84)),
            ((-3.51, 0.34, 3.73), (3.51, 0.34, 3.73)),
        ],
        "teal",
        0.09,
    )


def _signal_board(b):
    """A wired announcement board fed by the western obelisk."""
    x, y = -1.78, -0.68
    for dx in (-0.58, 0.58):
        b.beam((x + dx, y + 0.08, 0.015), (x + dx, y + 0.08, 1.87), 0.061)
    b.board(x, y, 1.42, 1.25, 0.70, "slate", notes=b.middle)
    b.box((x, y + 0.03, 1.86), (1.42, 0.28, 0.105), "patina")
    b.turned(-2.28, y, 1.90, [(0, 0.105), (0.09, 0.076), (0.15, 0.033)], "bronze", 8)
    if b.middle:
        b.path([(-2.28, y + 0.08, 1.98), (-2.44, -0.19, 2.32), (-2.54, 0.61, 2.47)], 0.018, "bronze")
        b.beam((-1.94, y - 0.09, 1.60), (-1.63, y - 0.09, 1.60), 0.029, "patina")
        b.beam((-1.78, y - 0.09, 1.45), (-1.78, y - 0.09, 1.68), 0.017, "bronze")


def ceremony(b):
    b.turned(
        0, 0.38, 0, [(0.01, 1.54), (0.19, 1.54), (0.25, 1.22), (0.42, 1.21), (0.51, 0.90)], "stone", 8, 0.84
    )
    b.turned(0, 0.38, 0.49, [(0, 0.72), (0.24, 0.58), (0.43, 0.44), (0.57, 0.57)], "patina", 8)
    hoop(b, 0, 0.38, 2.35, 1.40, 0, "bronze", 0.115)
    hoop(b, 0, 0.38, 2.35, 1.17, 0.83, "patina", 0.073)
    b.crystal(0, 0.38, 1.10, 0.35, 2.17)
    for sign in (-1, 1):
        x = sign * 2.54
        b.turned(
            x, 0.61, 0, [(0.01, 0.43), (0.28, 0.49), (0.48, 0.35), (2.50, 0.25), (2.67, 0.35)], "slate", 7
        )
        b.crystal(x, 0.61, 2.59, 0.235, 0.76)
        b.beam((x, 0.61, 2.61), (x - sign * 0.99, 0.60, 2.61), 0.048, "bronze")
        b.banner(x - sign * 0.57, 0.60, 2.56, 0.62, 1.14, "ochre" if sign < 0 else "indigo")
    b.table(1.85, -1.03, 1.53, 0.67, 0.67)
    b.board(1.84, -1.02, 0.99, 1.23, 0.58, "slate", notes=b.middle)
    _signal_board(b)


def beacon(b):
    b.turned(0, 0, 0, [(0.005, 1.08), (0.22, 1.14), (0.31, 0.94), (0.51, 0.89)], "stone", 8)
    b.turned(0, 0, 0.49, [(0, 0.63), (0.17, 0.7), (0.31, 0.50), (1.70, 0.34), (1.86, 0.48)], "slate", 7)
    for z, r in ((0.69, 0.61), (1.77, 0.44), (2.29, 0.47)):
        b.turned(0, 0, z, [(0, r), (0.09, r * 0.94)], "bronze", 7)
    hoop(b, 0, 0, 2.84, 0.64, 0.37, "bronze", 0.07)
    b.crystal(0, 0, 2.24, 0.23, 1.10)
    for i in (-1, 1):
        b.beam((i * 0.70, 0, 0.33), (i * 0.76, 0, 3.87), 0.055)
        b.banner(i * 0.74, -0.03, 3.70, 0.70, 1.18, "madder" if i < 0 else "teal")


def bench(b):
    b.table(0, 0, 2.08, 0.47, 0.49)
    for x in (-0.79, 0.79):
        b.beam((x, 0.16, 0.04), (x, 0.27, 0.91), 0.071)
    for z in (0.68, 0.86):
        b.box((0, 0.23, z), (2.05, 0.088, 0.12), "planks")


def planter(b):
    b.vessel(0, 0, 0, 0.49, 0.65, "pot")
    b.foliage(0, 0, 0.58, 0.88)
