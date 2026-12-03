"""Civic gathering places, exploration tent and communal fire pavilion."""

from math import cos, pi, sin, tau


def hall(b):
    # A tall longhouse prow and hanging clan standards frame the meeting table.
    for y in (-1.33, 1.56):
        for side in (-1, 1):
            b.footing(side * 2.64, y, 2.46)
            b.path(
                [(side * 3.16, y, 2.34), (side * 2.12, y, 2.99), (0, y, 4.08), (-side * 0.52, y, 4.56)],
                [0.12, 0.12, 0.11, 0.055],
                "timber",
            )
    b.prism(
        [(-3.19, 2.38), (-3.10, 2.57), (0, 4.17), (3.10, 2.57), (3.19, 2.38), (0, 3.92)],
        -1.75,
        1.97,
        "thatch",
    )
    for xx in (-2.08, 2.08):
        b.banner(xx, -1.56, 2.86, 0.80, 1.64, "madder")
        b.board(xx, 1.32, 1.45, 1.10, 0.87, notes=True)
    b.turned(0, -1.79, 3.18, [(0, 0.46), (0.09, 0.42)], "bronze", 8)
    b.prism([(-0.42, 3.33), (0, 3.75), (0.42, 3.33), (0, 2.85)], -1.84, -1.72, "ochre")
    b.prism([(-0.25, 3.32), (0, 3.57), (0.25, 3.32), (0, 3.08)], -1.87, -1.83, "teal")
    b.table(0, 0.13, 3.35, 1.12)
    for y in (-0.92, 1.13):
        b.table(0, y, 2.37, 0.41, 0.47)
    if b.middle:
        for x in (-1.22, 1.22):
            b.vessel(x, 0.15, 0.91, 0.14, 0.24, "pot")


def expedition(b):
    # Offset expedition tent: triangular closed ends retain an actual front opening.
    x = -0.91
    for y in (-1.40, 1.64):
        b.beam((x - 1.65, y, 0.025), (x, y, 3.10), 0.073)
        b.beam((x + 1.65, y, 0.025), (x, y, 3.10), 0.073)
    for side, mat in ((-1, "indigo"), (1, "linen")):
        b.fabric(
            [
                ((x + side * 1.87, -1.56, 0.24), (x + side * 1.87, 1.75, 0.24)),
                ((x + side * 0.89, -1.56, 1.46), (x + side * 0.89, 1.75, 1.46)),
                ((x, -1.56, 3.17), (x, 1.75, 3.17)),
            ],
            mat,
        )
    b.beam((x, -1.82, 3.14), (x, 1.92, 3.14), 0.072)
    b.banner(x, -1.67, 3.11, 0.59, 0.66, "madder")
    b.board(1.81, 0.84, 1.59, 2.28, 1.65, "linen", notes=False)
    for dx in (-0.79, 0.79):
        b.beam((1.81 + dx, 0.87, 0.015), (1.81 + dx, 0.86, 2.5), 0.075)
    if b.middle:
        for points in (
            (
                (0.90, 0.74, 1.12),
                (1.32, 0.74, 1.44),
                (1.65, 0.74, 1.48),
                (2.0, 0.74, 1.89),
                (2.62, 0.74, 2.0),
            ),
            ((1.00, 0.74, 1.83), (1.38, 0.74, 1.58), (1.78, 0.74, 1.80), (2.41, 0.74, 1.39)),
        ):
            b.path(points, 0.021, "teal")
        b.table(-0.72, -0.50, 1.84, 0.65, 0.78)
        b.crate((-2.61, -0.78, 0.34), (0.67, 0.64, 0.68))
    for dx, dy in ((-0.42, -0.26), (0.45, -0.20), (0, 0.48)):
        b.beam((1.78 + dx, -1.19 + dy, 0.025), (1.78, -1.19, 1.33), 0.043)
    b.beam((1.45, -1.17, 1.36), (2.26, -1.19, 1.65), 0.085, "bronze", 0.12)
    b.beam((1.44, -1.17, 1.355), (1.49, -1.17, 1.373), 0.092, "bluepot")


def hearth(b, x, y):
    count = 8 if b.middle else 6
    for i in range(count):
        a = tau * i / count
        b.stone_block((x + 0.49 * cos(a), y + 0.49 * sin(a), 0.12), (0.34, 0.32, 0.24), b.rng)
    for i in range(3):
        a = 0.35 + i * pi / 3
        b.beam(
            (x - 0.32 * cos(a), y - 0.32 * sin(a), 0.16 + i * 0.045),
            (x + 0.32 * cos(a), y + 0.32 * sin(a), 0.16 + i * 0.045),
            0.07,
            "pitch",
        )
    b.crystal(x - 0.08, y, 0.19, 0.11, 0.39, "amber")
    b.crystal(x + 0.1, y, 0.17, 0.08, 0.28, "amber")


def tavern(b):
    # Wide inn roof swept low over the rear tavern bar, leaving the fire court open.
    b.frame(0, 0.78, 5.73, 1.93, 2.85, 2.39)
    b.canopy(0, 0.79, 6.82, 2.92, 2.65, 1.19, ["thatch"] * 3, angle=-0.41)
    b.table(0.78, 0.56, 3.59, 0.79, 1.05)
    b.box((0.77, 0.22, 0.59), (3.51, 0.19, 0.82), "leather")
    for i in range(3 if b.middle else 2):
        b.vessel(-0.40 + i * 0.74, 0.56, 1.05, 0.11, 0.25, "bluepot" if i == 1 else "pot")
    for x, y in ((-2.01, -1.04), (2.11, -1.07)):
        b.table(x, y, 1.58, 0.74, 0.76)
        for sign in (-1, 1):
            b.table(x, y + sign * 0.62, 1.33, 0.32, 0.39)
    hearth(b, 0.03, -1.22)
    for x in (-2.60, 0, 2.60):
        b.lantern(x, -0.44, 2.08)
    if b.middle:
        b.barrel((-2.26, 0.56, 0.49), 0.41, 0.98)
        b.banner(1.81, -0.65, 2.61, 0.71, 0.56, "ochre")
