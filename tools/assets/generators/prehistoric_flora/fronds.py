"""Painted frond and leaf anatomies shared by the fern, cycadophyte and bennettitalean families.

All painters draw into a `Canvas` in UV units: base at `base`, growing along `angle`.
"""

from math import cos, pi, sin

import numpy as np

from . import canvas as cv


def lanceolate(power=0.75):
    """Half-width profile of a pointed blade (broadest below the middle)."""
    def profile(x):
        return np.clip(np.sin(np.pi * np.power(x, power)) * (1.0 - 0.15 * x), 0.0, 1.0)
    return profile


def linear(tip=0.12, base=0.85):
    """Strap blade with a rounded base and a short acute tip."""
    def profile(x):
        body = np.where(x < 0.08, base + (1 - base) * (x / 0.08), 1.0)
        return np.clip(body * np.where(x > 1 - tip, np.sqrt(np.clip((1 - x) / tip, 0, 1)), 1.0), 0, 1)
    return profile


def rounded(base=0.7):
    """Ovate pinnule attached by a broad base, rounded apex (coriaceous ferns)."""
    def profile(x):
        return np.clip(np.where(x < 0.5, base + (1 - base) * np.sin(x * np.pi), 1.0) * np.sqrt(np.clip(1.0 - (np.maximum(x - 0.45, 0) / 0.55) ** 2, 0, 1)), 0, 1)
    return profile


def parallel_veins(count):
    def veins(x, y):
        return (np.abs(np.sin(y * count * np.pi * 0.5)) ** 14) * (x > 0.04)
    return veins


def pinnate_veins(density):
    def veins(x, y):
        return np.abs(np.sin((x * density - np.abs(y) * density * 0.45) * np.pi)) ** 16 * (np.abs(y) > 0.12)
    return veins


def pinnate(c, rng, base, angle, length, rachis, pinna, pairs, extent, insert=1.0, bend=0.0, rachis_color=(0.3, 0.32, 0.18),
            start=0.06, alternate=0.5, terminal=True):
    """Rachis with `pairs` pinnae on both sides.

    `pinna(c, rng, p, a, length, t, side)` paints one pinna; `extent(t)` is the pinna length as
    a fraction of the frond length at position t; `insert` is the insertion angle (radians).
    """
    pts, angles = cv.curve(base, angle, length, bend, count=16)
    for k in range(pairs):
        t = start + (1.0 - start) * (k + 0.5) / pairs * 0.97
        for side in (-1, 1):
            tt = min(t + (alternate / pairs if side > 0 else 0.0), 0.99)
            p, a = cv.along(pts, angles, tt)
            ln = length * extent(tt) * rng.uniform(0.9, 1.08)
            if ln > 0.004:
                pinna(c, rng, p, a + side * insert * rng.uniform(0.92, 1.06), ln, tt, side)
    if terminal:
        p, a = cv.along(pts, angles, 0.985)
        pinna(c, rng, p, a, length * max(extent(0.98), 0.02), 1.0, 0)
    for (p0, p1), i in zip(zip(pts, pts[1:]), range(len(pts))):
        f0, f1 = i / (len(pts) - 1), (i + 1) / (len(pts) - 1)
        c.stroke(p0, p1, rachis * (1 - 0.75 * f0), rachis * (1 - 0.75 * f1), rachis_color, relief=0.014)
    return pts, angles


def blade_pinna(profile, width_ratio, colors, veins=None, midrib=0.0, rough=0.66, droop=0.0):
    """A pinna painter drawing one simple blade (optionally curving toward the frond apex)."""
    def paint(c, rng, p, a, ln, t, side):
        col0, col1 = colors(rng, t) if callable(colors) else colors
        if droop:
            mid = (p[0] + cos(a) * ln * 0.55, p[1] + sin(a) * ln * 0.55)
            c.blade(p, a, ln * 0.62, ln * width_ratio, profile, col0, col1, midrib=midrib, veins=veins, rough=rough)
            a2 = a - side * droop
            c.blade(mid, a2, ln * 0.48, ln * width_ratio * 0.82, lanceolate(0.45), col1, col1, midrib=midrib,
                    veins=veins, rough=rough)
        else:
            c.blade(p, a, ln, ln * width_ratio, profile, col0, col1, midrib=midrib, veins=veins, rough=rough)
    return paint


def shade(color, factor):
    return tuple(min(1.0, max(0.0, x * factor)) for x in color)


def mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def crozier(c, centre, radius, turns, width, color):
    """A fiddlehead coil (young fern frond) painted as a tightening spiral."""
    steps = int(36 * turns)
    prev = None
    for i in range(steps + 1):
        f = i / steps
        r = radius * (1.0 - 0.85 * f)
        ang = pi * 2 * turns * f
        p = (centre[0] + cos(ang) * r, centre[1] + sin(ang) * r)
        if prev is not None:
            c.stroke(prev, p, width * (1 - 0.5 * f), width * (1 - 0.5 * f), color, relief=0.012)
        prev = p
