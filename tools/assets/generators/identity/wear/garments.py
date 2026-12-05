"""Fitted surface grids that wear pieces turn into shells: rings around the torso and along limbs, cast
from outside against the body region they dress, bridged over concavities and lifted by an ease.

A grid is a (rows, cols, 3) array of points in reference space; rows run along the body (bottom to top
for the torso, root to tip for limbs) and columns around it, starting at the back (torso) or under the
limb, so texture seams sit where they show least.
"""

from math import cos, pi, sin

import numpy as np
from mathutils import Vector

from .body import fill_ring
from .shapes import arc

TORSO = ("pelvis", "spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r", "neck")
HIPS = TORSO + ("thigh_l", "thigh_r", "shin_l", "shin_r")   # shins: long coats and robes reach the knee


def close_ring(radii, window):
    """Morphological closing of periodic radii: concavities narrower than `window` samples are bridged."""
    if window < 1:
        return radii
    stack = np.stack([np.roll(radii, k) for k in range(-window, window + 1)])
    grown = stack.max(axis=0)
    stack = np.stack([np.roll(grown, k) for k in range(-window, window + 1)])
    return stack.min(axis=0)


def torso_directions(cols):
    """Horizontal unit directions from the back (column 0) through the right side, front and left."""
    angles = pi + 2 * pi * np.arange(cols) / cols
    return angles, np.stack((np.sin(angles), -np.cos(angles), np.zeros(cols)), axis=1)


def _torso_centre(body, z, tree, previous):
    front = body.cast(Vector((0, 0, z)), (0, -1, 0), tree)
    back = body.cast(Vector((0, 0, z)), (0, 1, 0), tree)
    if front is None or back is None:
        return previous
    return 0.5 * (front[1].y + back[1].y)


def torso_section(body, z, cols, tree, closing=2, centre_y=0.0, centre_x=0.0, reach=0.6):
    """(centre, body radii) of a horizontal section at height z (columns from `torso_directions`)."""
    _, dirs = torso_directions(cols)
    centre = Vector((centre_x, centre_y, z))
    radii = np.full(cols, np.nan)
    for k, direction in enumerate(dirs):
        hit = body.cast(centre, direction, tree, reach)
        if hit is not None:
            radii[k] = hit[0]
    return centre, close_ring(fill_ring(radii, 0.05), closing)


def torso(body, bottom, top, rows, cols, ease, step=0.004, closing=lambda z: 2, legs=True, hang=None):
    """A torso grid between per-column heights `bottom(angle)` and `top(angle)`, rows spaced by arc length
    along the surface. `ease(z, angles)` gives the lift above the body per column."""
    torso_tree, hip_tree = body.region(*TORSO), body.region(*HIPS)
    state = {"y": 0.0}

    def centre(z):
        state["y"] = _torso_centre(body, z, torso_tree, state["y"])
        return 0.0, state["y"]
    return stack(body, lambda z: hip_tree if legs and z < 0.98 else torso_tree, centre, bottom, top, rows, cols,
                 ease, step, closing, hang=hang)


def stack(body, tree, centre, bottom, top, rows, cols, ease, step=0.004, closing=lambda z: 2, reach=0.6, hang=None):
    """A grid of horizontal rings cast toward a vertical axis: `tree(z)` is the region met, `centre(z)` the
    axis (x, y). Rows run bottom to top between `bottom(angle)` and `top(angle)`, spaced by arc length,
    and are lifted where a coarse row spacing would cut a convex corner of the dense column. Below `hang`
    (a height) the cloth falls from the widest section above it instead of following the body in."""
    angles, dirs = torso_directions(cols)
    low = min(bottom(a) for a in angles)
    high = max(top(a) for a in angles)
    heights = np.arange(low - step, high + 2 * step, step)
    middles, radii = [], []
    for z in heights:
        x, y = centre(z)
        middle, ring = torso_section(body, z, cols, tree(z), closing(z), y, x, reach)
        middles.append(np.array(middle))
        radii.append(ring)
    middles, radii = np.array(middles), np.array(radii)
    if hang is not None:
        for i in range(len(heights) - 2, -1, -1):
            if heights[i] < hang:
                radii[i] = np.maximum(radii[i], radii[i + 1])
                middles[i, :2] = middles[i + 1, :2]
    radii = radii + np.array([np.broadcast_to(np.asarray(ease(z, angles), dtype=float), angles.shape) for z in heights])
    grid = np.zeros((rows, cols, 3))
    for c, angle in enumerate(angles):
        zs, rs = _column(heights, radii[:, c], bottom(angle), top(angle), rows)
        mid = np.stack([np.interp(zs, heights, middles[:, k]) for k in range(3)], axis=1)
        grid[:, c] = mid + dirs[c][None, :] * rs[:, None]
        grid[:, c, 2] = zs
    return grid


def _column(heights, radii, z0, z1, rows):
    """(heights, radii) of `rows` points spaced by arc length along a dense column between z0 and z1, each
    span lifted so the dense column never pokes out of the chord between two rows."""
    keep = (heights > z0) & (heights < z1)
    zs = np.concatenate(([z0], heights[keep], [z1]))
    rs = np.concatenate(([np.interp(z0, heights, radii)], radii[keep], [np.interp(z1, heights, radii)]))
    lengths = arc(np.stack((zs, rs), axis=1))
    targets = np.linspace(0.0, lengths[-1], rows)
    row_z = np.interp(targets, lengths, zs)
    row_r = np.interp(targets, lengths, rs)
    for _ in range(2):
        for k in range(rows - 1):
            inside = (zs > row_z[k]) & (zs < row_z[k + 1])
            if not inside.any():
                continue
            chord = np.interp(zs[inside], row_z[k:k + 2], row_r[k:k + 2])
            excess = (rs[inside] - chord).max()
            if excess > 0:
                row_r[k:k + 2] += excess
    return row_z, row_r


def polyline(points, stations):
    """Points and unit tangents at arc-length fractions `stations` of a polyline (tangents blended)."""
    points = np.array([tuple(p) for p in points], dtype=float)
    lengths = arc(points)
    at = np.asarray(stations) * lengths[-1]
    centres = np.stack([np.interp(at, lengths, points[:, k]) for k in range(3)], axis=1)
    ahead = np.stack([np.interp(np.minimum(at + 0.02, lengths[-1]), lengths, points[:, k]) for k in range(3)], 1)
    behind = np.stack([np.interp(np.maximum(at - 0.02, 0.0), lengths, points[:, k]) for k in range(3)], 1)
    tangents = ahead - behind
    tangents /= np.maximum(np.linalg.norm(tangents, axis=1, keepdims=True), 1e-9)
    return centres, tangents


def limb(body, path, stations, cols, ease, joints, up=(0, 0, 1), closing=1, reach=0.3, mirror=False):
    """Rings around a limb path at arc-length fractions `stations`. Column 0 points away from `up` (the
    underside); `mirror` (the body's right side) turns the other way so both sides map alike.
    `ease(s, angles)` lifts the cloth per station fraction s."""
    tree = body.region(*joints)
    centres, tangents = polyline(path, stations)
    angles = 2 * pi * np.arange(cols) / cols
    grid = np.zeros((len(stations), cols, 3))
    for r, (centre, tangent) in enumerate(zip(centres, tangents)):
        tangent = Vector(tangent)
        top = Vector(up) - tangent * Vector(up).dot(tangent)
        top = top.normalized() if top.length > 1e-6 else tangent.orthogonal()
        side = tangent.cross(top).normalized()
        if mirror:
            side = -side
        radii = np.full(cols, np.nan)
        dirs = [(-top * cos(a) + side * sin(a)) for a in angles]
        for k, direction in enumerate(dirs):
            hit = body.cast(Vector(centre), direction, tree, reach)
            if hit is not None:
                radii[k] = hit[0]
        radii = close_ring(fill_ring(radii, 0.04), closing) + np.asarray(ease(stations[r], angles), dtype=float)
        grid[r] = [tuple(Vector(centre) + d * radius) for d, radius in zip(dirs, radii)]
    return grid


def ripple(grid, amplitude, around, along, phase=0.0, wrap=True):
    """Radial folds: displace a tube grid outward by amplitude(row, col) * a wave of `around` periods
    around and `along` periods along it."""
    grid = np.asarray(grid, dtype=float)
    rows, cols = grid.shape[:2]
    centre = grid.mean(axis=1, keepdims=True)
    outward = grid - centre
    outward /= np.maximum(np.linalg.norm(outward, axis=2, keepdims=True), 1e-9)
    r = np.arange(rows)[:, None] / max(rows - 1, 1)
    c = np.arange(cols)[None, :] / cols
    wave = np.sin(2 * pi * (c * around + r * along) + phase) + 0.35 * np.sin(2 * pi * (c * around * 2.3 - r * along) + 1.7)
    amp = np.broadcast_to(np.asarray(amplitude, dtype=float), (rows, cols))
    return grid + outward * (amp * wave)[..., None]


def arc_vs(grid, length=None):
    """Local v per row by the mean arc length of the columns (0..1, or metres / `length` if given)."""
    distance = arc(np.asarray(grid).mean(axis=1))
    if length is None:
        return distance / max(distance[-1], 1e-9)
    return distance / length


def ring_us(grid, wrap=True):
    """Local u per column (plus the closing column) by the mean arc length around the rings."""
    grid = np.asarray(grid)
    if wrap:
        steps = np.linalg.norm(np.roll(grid, -1, axis=1) - grid, axis=2).mean(axis=0)
    else:
        steps = np.linalg.norm(np.diff(grid, axis=1), axis=2).mean(axis=0)
    distance = np.concatenate(([0.0], np.cumsum(steps)))
    return distance / distance[-1]
