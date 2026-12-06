"""Lower-body garments: the hip shell of trousers and skirts, leg tubes, boot shells and soles.

Legs and feet are dressed with horizontal rings cast toward a vertical axis that follows the limb (the
legs are near vertical in the canonical's A pose), so trousers, boots and greaves share one fitter.
Explorer and hunter layering (ART-017): legs keep at most 9 mm of ease below 0.50 m, boots at least 12 mm.
"""

import numpy as np

from .. import garments, shapes

THIGH_END = 0.47          # lowest hidden thigh vertex 0.485 m, less the 15 mm margin
SHIN_TOP = 0.522          # highest hidden shin vertex 0.507 m, plus the margin
CROTCH = 0.789            # lowest hidden pelvis vertex 0.804 m, less the margin
TROUSER_TOP = 1.085       # trousers reach the belt zone's top (belly border 1.065 m plus margin)
LEG = ("thigh", "shin")
FOOT = ("foot", "toe")


def joints(side, names):
    return tuple(f"{name}_{side}" for name in names)


def axis(body, side, names=LEG + FOOT, band=0.006):
    """The limb's vertical axis: (x, y) per height, the centre of the region's vertices in a height band,
    smoothed and held at the ends."""
    mask = np.isin(body.dominant, joints(side, names)) & body.usable
    points = body.points[mask]
    heights = np.arange(points[:, 2].min(), points[:, 2].max() + band, band)
    centres = []
    for z in heights:
        near = points[np.abs(points[:, 2] - z) < band]
        if len(near) < 3:
            centres.append(centres[-1] if centres else points[:, :2].mean(axis=0))
            continue
        centres.append((near[:, :2].min(axis=0) + near[:, :2].max(axis=0)) / 2)
    centres = np.array(centres)
    kernel = np.ones(5) / 5
    smooth = np.stack([np.convolve(np.pad(centres[:, k], 2, mode="edge"), kernel, "valid") for k in range(2)], 1)
    return lambda z: (float(np.interp(z, heights, smooth[:, 0])), float(np.interp(z, heights, smooth[:, 1])))


def leg_grid(body, side, bottom, top, ease, rows, cols, names=LEG, closing=1):
    """Rings around one leg between heights `bottom` and `top` (numbers or functions of the column angle)."""
    tree = body.region(*joints(side, names))
    low = bottom if callable(bottom) else (lambda a, z=bottom: z)
    high = top if callable(top) else (lambda a, z=top: z)
    return garments.stack(body, lambda z: tree, axis(body, side), low, high, rows, cols, ease,
                          closing=lambda z: closing, reach=0.25)


def leg(m, body, side, part, bottom, top, ease, rows, cols, thickness, folds=None, names=LEG, closing=1,
        solid=False):
    """A leg tube (thick, or a capped solid when its ends are never seen into). Returns the grid."""
    grid = leg_grid(body, side, bottom, top, ease, rows, cols, names, closing)
    if folds:
        grid = folds(grid)
    if solid:
        capped(m, grid, part, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    else:
        shapes.tube(m, grid, part, thickness, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    return grid


def hips(m, body, part, bottom, top, ease, rows, cols, thickness, folds=None):
    """The hip shell of trousers: around both legs at the crotch, up to the waist."""
    low = bottom if callable(bottom) else (lambda a, z=bottom: z)
    high = top if callable(top) else (lambda a, z=top: z)
    grid = garments.torso(body, low, high, rows, cols, ease, legs=True)
    if folds:
        grid = folds(grid)
    shapes.tube(m, grid, part, thickness, us=garments.ring_us(grid), vs=garments.arc_vs(grid))
    return grid


def boot(m, body, side, part, top, ease, rows, cols, folds=None, base=0.006):
    """A boot shell (capped solid) from the sole line up the shin, fitted to foot, toe and shin."""
    return leg(m, body, side, part, base, top, ease, rows, cols, 0.0, folds, ("foot", "toe", "shin"), 2, True)


def prism(m, ring_low, ring_high, part, island=-1, repeat=0.2):
    """A closed solid between two closed rings of the same count (a sole, a rim): side wall and two fans."""
    rings = [list(ring_low), list(ring_high)]
    count = len(rings[0])
    ids = [[m.point(tuple(p), part, island) for p in ring] for ring in rings]
    us = shapes.pingpong(shapes.arc(rings[0] + rings[0][:1]), repeat)
    start = len(m.faces)
    m.grid(ids, part, us, [0.0, 0.25], True)
    for k, ring in enumerate(rings):
        centre = np.mean(np.array([tuple(p) for p in ring]), axis=0)
        middle = m.point(tuple(centre), part, island)
        uv = [(0.5 + 0.45 * np.cos(2 * np.pi * i / count), 0.5 + 0.45 * np.sin(2 * np.pi * i / count))
              for i in range(count)]
        m.fan(ids[k], middle, uv, (0.5, 0.5), part, False)
    shapes.orient(m, start)
    return ids


def sole(m, grid, part, depth=0.014, lip=0.004, lift=-0.002):
    """A sole under the first ring of a boot grid: the ring flattened, grown by `lip`, `depth` thick."""
    ring = np.array(grid[0], dtype=float)
    centre = ring.mean(axis=0)
    out = ring - centre
    out[:, 2] = 0
    norm = np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    grown = ring + out / norm * lip
    low = grown.copy()
    low[:, 2] = lift
    high = grown.copy()
    high[:, 2] = lift + depth
    return prism(m, low, high, part)


def capped(m, grid, part, island=-1, us=None, vs=None, bands=None):
    """A closed solid over a ring grid: its wall and a fan at each end. `bands` [(first row, last row, part)]
    paints row ranges with other parts (each band maps its own v from 0 to 1)."""
    grid = np.asarray(grid, dtype=float)
    rows, cols = grid.shape[:2]
    us = np.linspace(0.0, 1.0, cols + 1) if us is None else us
    vs = np.linspace(0.0, 1.0, rows) if vs is None else np.asarray(vs)
    bands = bands or [(0, rows - 1, part)]
    ids = [[m.point(tuple(p), part, island) for p in row] for row in grid]
    start = len(m.faces)
    for first, last, band in bands:
        local = garments.arc_vs(grid[first:last + 1]) if len(bands) > 1 else vs[first:last + 1]
        m.grid(ids[first:last + 1], band, us, local, True)
    for r, band, v in ((0, bands[0][2], 0.0), (rows - 1, bands[-1][2], 1.0)):
        centre = m.point(tuple(grid[r].mean(axis=0)), band, island)
        m.fan(ids[r], centre, [(us[c], v) for c in range(cols)], (0.5, v), band, False)
    shapes.orient(m, start)
    return ids
