"""Opaque layered hair, with ridges running from the hairline into the swept crown."""

from math import cos, sin, tau, pi
from .face import section


def point(theta, t, face_width, raised=0, style=0):
    f = cos(theta)
    side = abs(sin(theta))
    hairline = 1.598 + 0.094 * max(0, f) ** 0.6 + 0.032 * side
    hairline -= (0.005 + 0.009 * (1 + sin(3 * theta + 0.8)) * 0.5) * max(0, f)
    hairline += 0.008 * max(0, f) * sin(2 * theta + 0.15) + (0.005 if style == 1 else 0)
    hairline -= 0.018 * side**8
    z = hairline + (1.752 - hairline) * t
    width, front, back = section(z)
    wave = (0.5 + 0.5 * cos(12 * (theta - 0.32 * sin(pi * t * 0.9)))) ** 2
    # The hair thins to the hairline instead of ending in a thick lip.
    edge = 0.22 + 0.78 * min(1.0, t / 0.23)
    bulge = (0.0025 + 0.0036 * sin(pi * t) + (0.0054 if style != 1 else 0.003) * wave + raised) * (
        1 - 0.76 * t * t
    ) * edge
    return (
        (width * face_width + bulge) * sin(theta),
        0.004 - ((front if f > 0 else back) + bulge) * f,
        z + 0.002 + 0.005 * t,
    )


def build(p, a, style, outfit):
    # Helmet, sun hat and visor carry the crown silhouette. The braid and granary bun already belong to their outfits.
    if outfit in (1, 3, 5):
        return
    n = 24 * p.detail
    rings = []
    for t in (0, 0.23, 0.51, 0.77, 0.92, 1):
        rings.append(
            [p.point(point((i / n - 0.5) * tau, t, a["face_width"], style=style), "head") for i in range(n)]
        )
    p.grid(rings, "hair")
    p.cap(rings[-1], "hair", False)
    for side in (-1, 1):
        p.tube(
            [
                ((side * 0.072 * a["face_width"], -0.032, 1.690), 0.014, 0.009, "head"),
                ((side * 0.073 * a["face_width"], -0.034, 1.669), 0.010, 0.006, "head"),
                ((side * 0.070 * a["face_width"], -0.036, 1.650), 0.005, 0.003, "head"),
                ((side * 0.066 * a["face_width"], -0.037, 1.645), 0.002, 0.001, "head"),
            ],
            "hair",
            6,
        )
    if style in (0, 2) and outfit == 0:
        p.tube(
            [
                ((0, 0.090, 1.687), 0.025, 0.024, "head"),
                ((-0.002, 0.111, 1.689), 0.031, 0.027, "head"),
                ((-0.006, 0.127, 1.674), 0.029, 0.022, "head"),
                ((-0.004, 0.131, 1.658), 0.018, 0.013, "head"),
                ((0, 0.126, 1.651), 0.008, 0.006, "head"),
            ],
            "hair",
            8,
            axis=(1, 0, 0),
        )
