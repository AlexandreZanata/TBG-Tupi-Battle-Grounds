"""Signed distance primitives and a sparse dense-grid evaluator (numpy only).

Anatomical masses are smooth-unioned on a regular grid. Each primitive
updates only the block its bounds touch; the polynomial smooth minimum is
exact once two distances differ by more than the blend radius, so blocks
inflated by the reach of that blend reproduce the full evaluation near the
surface.
"""

from dataclasses import dataclass, field

import numpy as np


@dataclass
class Prim:
    """One anatomical mass. `bones` drive its skin weights (weights.py)."""

    kind: str  # "cone", "ellipsoid", "plane" or "sheet"
    a: tuple
    b: tuple = (0.0, 0.0, 0.0)
    r1: float = 0.0
    r2: float = 0.0
    aspect: tuple = (1.0, 1.0)  # cone cross-section scale along (up, across)
    radii: tuple = (0.0, 0.0, 0.0)  # ellipsoid radii along (across, length, up)
    axis: tuple = (0.0, -1.0, 0.0)  # ellipsoid length axis
    up: tuple = (0.0, 0.0, 1.0)
    k: float = 0.03
    subtract: bool = False
    bones: tuple = ()
    group: str = "body"
    root: bool = False
    tags: dict = field(default_factory=dict)
    outline: tuple = ()  # counterclockwise (Y, Z) polygon for a sagittal sheet
    bevel: float = 0.0


def _frame(axis, up):
    u = np.asarray(axis, float)
    u = u / np.linalg.norm(u)
    hint = np.asarray(up, float)
    if abs(float(np.dot(hint, u))) > 0.95:
        hint = np.array((0.0, 1.0, 0.0)) if abs(u[1]) < 0.9 else np.array((1.0, 0.0, 0.0))
    v = hint - u * np.dot(hint, u)
    v /= np.linalg.norm(v)
    return u, v, np.cross(u, v)


def _sheet_distance(prim, points):
    """A rounded extrusion with a continuous interior and no overlapping ribs."""
    lateral = points[..., 1:]
    outside = np.full(lateral.shape[:-1], np.inf)
    inside = np.full_like(outside, -np.inf)
    for a, b in zip(prim.outline, (*prim.outline[1:], prim.outline[0])):
        delta = lateral - a
        edge = np.subtract(b, a)
        t = np.clip((delta @ edge) / (edge @ edge), 0.0, 1.0)
        outside = np.minimum(outside, np.linalg.norm(delta - t[..., None] * edge, axis=-1))
        signed = (edge[1] * delta[..., 0] - edge[0] * delta[..., 1]) / np.linalg.norm(edge)
        inside = np.maximum(inside, signed)
    profile = np.where(inside <= 0, inside, outside)
    # A shallow camber replaces the exact planes that leave sliver triangles
    # during quadric collapse and fold the corresponding bake rays.
    depth = np.maximum(0.0, -profile)
    camber = 0.65 * prim.bevel * depth / (depth + 4.0 * prim.bevel)
    thickness = np.abs(points[..., 0]) - prim.r1 - camber
    return (np.hypot(np.maximum(0.0, profile), np.maximum(0.0, thickness))
            + np.minimum(0.0, np.maximum(profile, thickness)) - prim.bevel)


def distance(prim, points):
    """Approximate signed distance of `points` (N, 3) to one primitive."""
    if prim.kind == "sheet":
        return _sheet_distance(prim, points)
    if prim.kind == "plane":
        normal = np.asarray(prim.axis, float)
        return -((points - np.asarray(prim.a)) @ (normal / np.linalg.norm(normal)))
    if prim.kind == "ellipsoid":
        u, v, w = _frame(prim.axis, prim.up)
        rel = points - np.asarray(prim.a)
        # Radii are (across, length, up); the frame is (length, up, across).
        local = np.stack((rel @ w, rel @ u, rel @ v), axis=-1) / np.asarray(prim.radii)
        k0 = np.linalg.norm(local, axis=-1)
        k1 = np.linalg.norm(local / np.asarray(prim.radii), axis=-1)
        return k0 * (k0 - 1.0) / np.maximum(k1, 1e-9)
    a, b = np.asarray(prim.a, float), np.asarray(prim.b, float)
    height = float(np.linalg.norm(b - a))
    u, v, w = _frame(b - a, prim.up)
    rel = points - a
    up_scale, across_scale = prim.aspect
    along = rel @ u
    radial = np.hypot(rel @ v / up_scale, rel @ w / across_scale)
    slope = (prim.r1 - prim.r2) / height
    cosine = np.sqrt(max(1e-9, 1.0 - slope * slope))
    k = -slope * radial + cosine * along
    side = cosine * radial + slope * along - prim.r1
    start = np.hypot(radial, along) - prim.r1
    end = np.hypot(radial, along - height) - prim.r2
    result = np.where(k < 0.0, start, np.where(k > cosine * height, end, side))
    return result * min(1.0, up_scale, across_scale)


def bounds(prim):
    if prim.kind == "sheet":
        edge = np.asarray(prim.outline)
        lo = np.r_[-prim.r1, edge.min(axis=0)]
        hi = np.r_[prim.r1, edge.max(axis=0)]
        pad = np.array((1.65, 1.0, 1.0)) * prim.bevel
        return lo - pad, hi + pad
    if prim.kind == "plane":
        return np.full(3, -np.inf), np.full(3, np.inf)
    if prim.kind == "ellipsoid":
        u, v, w = _frame(prim.axis, prim.up)
        axes = np.stack((w * prim.radii[0], u * prim.radii[1], v * prim.radii[2]))
        extent = np.sqrt((axes ** 2).sum(axis=0))
        center = np.asarray(prim.a)
        return center - extent, center + extent
    reach = max(prim.r1, prim.r2) * max(1.0, *prim.aspect)
    ends = np.stack((prim.a, prim.b))
    return ends.min(axis=0) - reach, ends.max(axis=0) + reach


def blend_reach(prim):
    """How far beyond its bounds a primitive can still change the union.

    The ellipsoid and flattened-cone distances are estimates that read short off the axes of a flat
    mass, by up to the ratio of its radii. A flat muscle with a wide blend therefore reaches further
    than the blend radius, and a block cut at that radius leaves a step on the surface.
    """
    if prim.kind == "ellipsoid":
        return prim.k * min(max(prim.radii) / min(prim.radii), 4.0)
    if prim.kind == "cone":
        return prim.k / min(1.0, *prim.aspect)
    return prim.k


def smooth_union(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0.0, 1.0)
    return b + (a - b) * h - k * h * (1.0 - h)


def smooth_subtract(a, b, k):
    """Remove the solid `b` from `a`."""
    h = np.clip(0.5 - 0.5 * (a + b) / k, 0.0, 1.0)
    return a + (-b - a) * h + k * h * (1.0 - h)


def evaluate(prims, voxel, outside=0.05):
    """Return (field, origin) on a grid covering every union primitive."""
    unions = [prim for prim in prims if not prim.subtract]
    pad = max(prim.k for prim in prims) + 3 * voxel
    low = np.min([bounds(prim)[0] for prim in unions], axis=0) - pad
    high = np.max([bounds(prim)[1] for prim in unions], axis=0) + pad
    # Center a voxel on the X = 0 plane so the mirrored halves sample identically.
    reach = max(-low[0], high[0])
    low[0] = -(np.ceil(reach / voxel) + 0.5) * voxel
    high[0] = -low[0]
    shape = tuple(int(n) for n in np.ceil((high - low) / voxel).astype(int) + 1)
    grid = np.full(shape, outside, dtype=np.float32)
    for prim in prims:
        box_low, box_high = bounds(prim)
        inflate = blend_reach(prim) + 3 * voxel
        box_low = np.maximum(box_low - inflate, low)
        box_high = np.minimum(box_high + inflate, high)
        start = np.maximum(np.floor((box_low - low) / voxel).astype(int), 0)
        stop = np.minimum(np.ceil((box_high - low) / voxel).astype(int) + 1, shape)
        if np.any(stop <= start):
            continue
        axes = [low[i] + np.arange(start[i], stop[i]) * voxel for i in range(3)]
        xs, ys, zs = np.meshgrid(*axes, indexing="ij")
        points = np.stack((xs.ravel(), ys.ravel(), zs.ravel()), axis=-1)
        values = distance(prim, points).reshape(xs.shape).astype(np.float32)
        block = grid[start[0]:stop[0], start[1]:stop[1], start[2]:stop[2]]
        merge = smooth_subtract if prim.subtract else smooth_union
        block[...] = merge(block, values, prim.k)
    return grid, low
