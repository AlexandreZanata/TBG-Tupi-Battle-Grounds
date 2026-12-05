"""Head pieces: caps, helmets and hoods as domes around the head with one opening, cast onto the head and
neck and lifted by an ease. Every head piece rides the `head` joint only (ART-017 Head) and keeps 40 mm in
front of the eyes."""

from math import cos, pi, sin

import numpy as np
from mathutils import Vector

from .. import garments, shapes

HEAD = ("head", "neck")


def centre(body):
    """The skull's centre: the middle of the head-dominated vertices above the ears' lowest point."""
    mask = (body.dominant == "head") & body.usable
    points = body.points[mask]
    upper = points[points[:, 2] > np.percentile(points[:, 2], 35)]
    low, high = upper.min(axis=0), upper.max(axis=0)
    return Vector(((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2 - 0.01))


def dome_grid(body, axis, opening, ease, rows, cols, reach=0.3, closing=1, end=172.0, tree=None, middle=None):
    """Rings around `axis` (the opening's direction) from `opening` degrees off it to `end` degrees: each
    point cast toward the skull centre onto the head and neck, lifted by `ease(theta, phi)` (degrees,
    radians). Row 0 is the opening's rim."""
    tree = tree or body.region(*HEAD)
    middle = middle or centre(body)
    axis = Vector(axis).normalized()
    ref = Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((0, -1, 0))
    ref = (ref - axis * ref.dot(axis)).normalized()
    side = axis.cross(ref)
    thetas = np.linspace(opening, end, rows)
    phis = 2 * pi * np.arange(cols) / cols
    grid = np.zeros((rows, cols, 3))
    for r, theta in enumerate(np.radians(thetas)):
        radii = np.full(cols, np.nan)
        dirs = []
        for c, phi in enumerate(phis):
            direction = axis * cos(theta) + (ref * cos(phi) + side * sin(phi)) * sin(theta)
            dirs.append(direction)
            hit = body.cast(middle, direction, tree, reach)
            if hit is not None:
                radii[c] = hit[0]
        radii = garments.close_ring(garments.fill_ring(radii, 0.10), closing)
        for c, direction in enumerate(dirs):
            grid[r, c] = tuple(middle + direction * (radii[c] + ease(thetas[r], phis[c])))
    return grid, middle


def dome(m, part, grid, thickness, island=-1, us=None, vs=None):
    """A thick dome: the grid's outer wall closed at its last row by a pole, an inner wall, and the rim."""
    grid = np.asarray(grid, dtype=float)
    rows, cols = grid.shape[:2]
    us = np.linspace(0.0, 1.0, cols + 1) if us is None else us
    vs = np.linspace(0.0, 1.0, rows) if vs is None else vs
    normal = shapes.grid_normals(grid, True)
    centre = grid.reshape(-1, 3).mean(axis=0)
    if (normal * (grid - centre)).sum() < 0:
        normal = -normal
    inner = grid - normal * thickness
    start = len(m.faces)
    outer_ids = [[m.point(tuple(p), part, island) for p in row] for row in grid]
    inner_ids = [[m.point(tuple(p), part, island) for p in row] for row in inner]
    m.grid(outer_ids, part, us, vs, True)
    m.grid(inner_ids, part, us, vs, True, reverse=True)
    pole_out = m.point(tuple(grid[-1].mean(axis=0) + (grid[-1].mean(axis=0) - grid[-2].mean(axis=0)) * 0.3), part,
                       island)
    pole_in = m.point(tuple(inner[-1].mean(axis=0)), part, island)
    ring_uv = [(us[c], vs[-1]) for c in range(cols)]
    m.fan(outer_ids[-1], pole_out, ring_uv, (0.5, 1.0), part, False)
    m.fan(inner_ids[-1], pole_in, ring_uv, (0.5, 1.0), part, True)
    m.zip(outer_ids[0], inner_ids[0], [(us[c], 0.0) for c in range(cols)], [(us[c], 0.0) for c in range(cols)],
          part, False)
    shapes.orient(m, start)
    return outer_ids


def rim_path(grid, row=0, lift=0.0):
    """Closed path along one ring of a dome grid, lifted outward from the dome, and its outward normals."""
    ring = np.asarray(grid[row], dtype=float)
    centre = np.asarray(grid, dtype=float).reshape(-1, 3).mean(axis=0)
    out = ring - centre
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    return [Vector(p) for p in ring + out * lift], [Vector(n) for n in out]
