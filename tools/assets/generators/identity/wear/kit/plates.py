"""Rigid plates that lie on the body: bone plates, osteoderm scutes, iron lames and bronze discs.

A plate is a small grid laid out in a tangent frame (`centre`, outward `normal`, `up`), dropped onto a body
region along the normal and lifted by an offset, so it hugs the surface beneath it; then it becomes a
closed slab and one rigid island (ART-017 Fit). Rows of plates overlap like scales: each row sits a little
further out than the one above it so the lower edge always laps over the next.
"""

from math import cos, pi, sin

import numpy as np
from mathutils import Vector

from .. import shapes


def frame(normal, up=(0, 0, 1)):
    """(normal, side, up) unit vectors of a tangent frame (side = up x normal, to the body's left)."""
    normal = Vector(normal).normalized()
    up = Vector(up) - normal * Vector(up).dot(normal)
    up = up.normalized() if up.length > 1e-6 else normal.orthogonal().normalized()
    return normal, up.cross(normal).normalized(), up


def conform(body, tree, centre, normal, up, size, rows, cols, offset, bulge=0.0, outline=None, floor=None):
    """A (rows, cols, 3) grid over a `size` (width, height) rectangle in the tangent frame, each point cast
    onto `tree` along -normal and lifted by `offset` (+ `bulge` at the middle). `outline(u, v)` in [-1, 1]
    may shrink the width per row (a tapered or rounded plate); `floor` keeps a minimum lift over the body."""
    normal, side, up = frame(normal, up)
    width, height = size
    grid = np.zeros((rows, cols, 3))
    for r, v in enumerate(np.linspace(-1.0, 1.0, rows)):
        for c, u in enumerate(np.linspace(-1.0, 1.0, cols)):
            scale = outline(u, v) if outline else 1.0
            point = Vector(centre) + side * (u * scale * width / 2) + up * (v * height / 2)
            hit = body.cast(point, normal, tree, 0.25)
            base = hit[1] if hit is not None else point
            lift = offset + bulge * (1 - u * u) * (1 - 0.5 * v * v)
            grid[r, c] = tuple(base + normal * lift)
    if floor is not None:
        grid = body.push_out(grid, floor, tree)
    return grid


def plate(m, body, tree, part, centre, normal, up, size, offset, thickness=0.004, rows=3, cols=4, bulge=0.0,
          outline=None, island=None, joint=None, floor=None):
    """A conforming slab plate as its own rigid island (or `island`). Returns (grid, island)."""
    grid = conform(body, tree, centre, normal, up, size, rows, cols, offset, bulge, outline, floor)
    island = m.island(joint) if island is None else island
    shapes.slab(m, grid, part, thickness, island)
    return grid, island


def rounded(power=4.0, tip=0.3):
    """An outline that rounds a plate's lower corners (a scale or a lame tip), keeping `tip` of the width."""
    return lambda u, v: max((1 - max(-v, 0) ** power) ** (1 / power), tip) if v < 0 else 1.0


def tapered(top=1.0, bottom=0.6):
    """An outline narrowing linearly from the top row to the bottom row."""
    return lambda u, v: bottom + (top - bottom) * (v + 1) / 2


def around(body, z, angle, tree, centre=(0.0, 0.0)):
    """(surface point, outward horizontal normal) of the body at height z and torso column angle (pi back,
    2 pi front), cast toward the vertical axis through `centre`."""
    direction = Vector((sin(angle), -cos(angle), 0.0))
    hit = body.cast(Vector((centre[0], centre[1], z)), direction, tree, 0.6)
    point = hit[1] if hit is not None else Vector((centre[0], centre[1], z)) + direction * 0.15
    return point, direction


def row_angles(count, start, end):
    """`count` torso column angles evenly spread from `start` to `end`."""
    return list(np.linspace(start, end, count)) if count > 1 else [(start + end) / 2]


FRONT, BACK, LEFT, RIGHT = 2 * pi, pi, 2.5 * pi, 1.5 * pi
