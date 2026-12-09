"""Distance field of a landform: sculpt primitives plus boxes, basalt prisms and erosion.

Extends `sculpt.sdf` with two solids the shared evaluator lacks, a rounded box and a
hexagonal prism (both turned about Z), and with whole-field displacement: horizontal
strata ledges (soft and hard beds weather back at different rates) and a lumpy fBm
skin. Polygonised with OpenVDB like `sculpt.surface.field_mesh`.
"""

from dataclasses import dataclass

import bmesh
import numpy as np
import openvdb

from generators.sculpt import sdf
from generators.sculpt.surface import _mesh_from_arrays, _taubin_smooth


@dataclass
class Solid:
    kind: str                    # "box" or "hex"
    centre: tuple
    half: tuple                  # box: half extents (x, y, z); hex: (inradius, inradius, half height)
    yaw: float = 0.0
    round: float = 0.05
    k: float = 0.05
    tilt: tuple = (0.0, 0.0)     # small lean of the solid's axis (x, y slope per metre of height)
    subtract: bool = False


@dataclass
class Drape:
    """A blanket (snow, drifted sand) laid over the eroded landform above `floor` metres.

    The landform's field is dilated by `thick`, ramping in over `blend` metres above the
    floor so the blanket feathers out instead of ending in a step.
    """
    thick: float
    floor: float
    blend: float = 0.1
    k: float = 0.02
    wobble: float = 0.0          # the floor rises and falls by this much (fBm over x/y)
    wobble_scale: float = 1.0    # features per metre
    seed: int = 0
    subtract: bool = False


def _local(solid, points):
    rel = points - np.asarray(solid.centre)
    rel = rel - np.stack((rel[:, 2] * solid.tilt[0], rel[:, 2] * solid.tilt[1], np.zeros(len(rel))), axis=-1)
    c, s = np.cos(-solid.yaw), np.sin(-solid.yaw)
    x = rel[:, 0] * c - rel[:, 1] * s
    y = rel[:, 0] * s + rel[:, 1] * c
    return x, y, rel[:, 2]


def solid_distance(solid, points):
    x, y, z = _local(solid, points)
    hx, hy, hz = solid.half
    r = solid.round
    if solid.kind == "box":
        q = np.stack((np.abs(x) - hx + r, np.abs(y) - hy + r, np.abs(z) - hz + r), axis=-1)
        return np.linalg.norm(np.maximum(q, 0.0), axis=-1) + np.minimum(q.max(axis=-1), 0.0) - r
    # Hexagonal prism (inradius hx) with a slightly rounded rim.
    kx, ky, kz = -0.8660254, 0.5, 0.57735
    px, py = np.abs(x), np.abs(y)
    dot = np.minimum(kx * px + ky * py, 0.0)
    px, py = px - 2.0 * dot * kx, py - 2.0 * dot * ky
    inner = hx - r
    dx = np.hypot(px - np.clip(px, -kz * inner, kz * inner), py - inner) * np.sign(py - inner)
    dz = np.abs(z) - (hz - r)
    return np.minimum(np.maximum(dx, dz), 0.0) + np.hypot(np.maximum(dx, 0.0), np.maximum(dz, 0.0)) - r


def _bounds(item):
    if isinstance(item, Solid):
        reach = max(item.half) * 1.5 + abs(item.tilt[0]) * item.half[2] + abs(item.tilt[1]) * item.half[2]
        c = np.asarray(item.centre)
        return c - reach, c + reach
    return sdf.bounds(item)


def _value_noise(points, scale, seed):
    """Smooth 3D value noise in [-1, 1] at `points` (N, 3)."""
    rng = np.random.default_rng(seed)
    table = rng.uniform(-1.0, 1.0, 4096).astype(np.float32)
    p = points * scale
    i = np.floor(p).astype(np.int64)
    f = p - i
    f = f * f * (3.0 - 2.0 * f)

    def h(ix, iy, iz):
        return table[(ix * 73856093 ^ iy * 19349663 ^ iz * 83492791) & 4095]

    out = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (f[:, 0] if dx else 1 - f[:, 0]) * (f[:, 1] if dy else 1 - f[:, 1]) * (f[:, 2] if dz else 1 - f[:, 2])
                out = out + w * h(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz)
    return out


def fbm(points, scale, seed, octaves=3):
    total, amp, norm = 0.0, 1.0, 0.0
    for o in range(octaves):
        total = total + amp * _value_noise(points, scale * 2 ** o, seed + o)
        norm += amp
        amp *= 0.5
    return total / norm


@dataclass
class Erosion:
    """Whole-field displacement (metres): strata ledges and a lumpy weathering skin."""
    strata: float = 0.0          # ledge depth
    period: float = 0.6          # bed thickness
    lumps: float = 0.0           # fBm amplitude
    lump_scale: float = 1.0      # fBm features per metre
    seed: int = 0

    def apply(self, points, values):
        if self.strata:
            wobble = fbm(points * np.array((1.0, 1.0, 0.0)), 0.35, self.seed + 11, 2) * 0.35
            phase = points[:, 2] / self.period + wobble
            bed = phase - np.floor(phase)
            # Hard beds (lower part of each period) stand out, soft beds recede.
            values = values + self.strata * np.clip((bed - 0.55) * 3.0, 0.0, 1.0)
        if self.lumps:
            values = values + self.lumps * fbm(points, self.lump_scale, self.seed, 3)
        return values


def evaluate(items, voxel, erosion=None, outside=0.05, bare=None):
    """Signed distance grid and its origin. `bare`, a list, receives the field before drapes."""
    drapes = [item for item in items if isinstance(item, Drape)]
    items = [item for item in items if not isinstance(item, Drape)]
    # Untouched voxels hold `outside`; it must exceed every later displacement (erosion, drape),
    # or the far field would dip below zero and grow floating islands.
    reach = (erosion.strata + erosion.lumps if erosion else 0.0) + sum(d.thick for d in drapes)
    outside = max(outside, 2.0 * reach + 4 * voxel)
    unions = [item for item in items if not getattr(item, "subtract", False)]
    pad = (max(getattr(item, "k", 0.05) for item in items) + 3 * voxel + (erosion.strata + erosion.lumps if erosion else 0)
           + sum(d.thick for d in drapes))
    low = np.min([_bounds(item)[0] for item in unions], axis=0) - pad
    high = np.max([_bounds(item)[1] for item in unions], axis=0) + pad
    shape = tuple(int(n) for n in np.ceil((high - low) / voxel).astype(int) + 1)
    grid = np.full(shape, outside, dtype=np.float32)
    axes = [low[i] + np.arange(shape[i]) * voxel for i in range(3)]
    for item in items:
        box_low, box_high = _bounds(item)
        inflate = getattr(item, "k", 0.05) * 3 + 3 * voxel + sum(d.thick for d in drapes)
        start = np.maximum(np.floor((np.maximum(box_low - inflate, low) - low) / voxel).astype(int), 0)
        stop = np.minimum(np.ceil((np.minimum(box_high + inflate, high) - low) / voxel).astype(int) + 1, shape)
        if np.any(stop <= start):
            continue
        xs, ys, zs = np.meshgrid(*[axes[i][start[i]:stop[i]] for i in range(3)], indexing="ij")
        points = np.stack((xs.ravel(), ys.ravel(), zs.ravel()), axis=-1)
        values = (solid_distance(item, points) if isinstance(item, Solid) else sdf.distance(item, points))
        values = values.reshape(xs.shape).astype(np.float32)
        block = grid[start[0]:stop[0], start[1]:stop[1], start[2]:stop[2]]
        merge = sdf.smooth_subtract if getattr(item, "subtract", False) else sdf.smooth_union
        block[...] = merge(block, values, item.k)
    if erosion is not None:
        xs, ys, zs = np.meshgrid(*axes, indexing="ij")
        points = np.stack((xs.ravel(), ys.ravel(), zs.ravel()), axis=-1)
        near = np.abs(grid.ravel()) < (erosion.strata + erosion.lumps) * 2 + 4 * voxel
        flat = grid.ravel().copy()
        flat[near] = erosion.apply(points[near], flat[near])
        grid = flat.reshape(grid.shape)
    if bare is not None:
        bare.append(grid.copy())
    z = axes[2][None, None, :].astype(np.float32)
    for drape in drapes:
        floor = drape.floor
        if drape.wobble:
            gx, gy = np.meshgrid(axes[0], axes[1], indexing="ij")
            plane = np.stack((gx.ravel(), gy.ravel(), np.zeros(gx.size)), axis=-1)
            floor = floor + drape.wobble * fbm(plane, drape.wobble_scale, drape.seed, 3).reshape(gx.shape)[..., None]
        ramp = np.clip((z - floor) / max(drape.blend, 1e-6), 0.0, 1.0)
        blanket = np.maximum(grid - drape.thick * ramp, floor - z)
        grid = sdf.smooth_union(grid, blanket, drape.k).astype(np.float32)
    return grid, low


def _sample(grid, origin, voxel, points):
    """Trilinear sample of a grid at world points (clamped to the grid)."""
    f = (points - origin) / voxel
    i = np.clip(np.floor(f).astype(np.int64), 0, np.array(grid.shape) - 2)
    t = np.clip(f - i, 0.0, 1.0)
    out = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (t[:, 0] if dx else 1 - t[:, 0]) * (t[:, 1] if dy else 1 - t[:, 1]) * (t[:, 2] if dz else 1 - t[:, 2])
                out = out + w * grid[i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz]
    return out


def field_mesh(name, items, voxel, erosion=None, smooth=3):
    """Polygonised landform. With a drape, a point attribute `drape` (0 bare rock .. 1) marks
    how far each vertex stands off the bare landform, for the sculpt material to paint."""
    bare = []
    grid, origin = evaluate(items, voxel, erosion, bare=bare)
    volume = openvdb.FloatGrid(background=float(grid.max()))
    volume.copyFromArray(grid, ijk=(0, 0, 0), tolerance=0.0)
    volume.transform = openvdb.createLinearTransform(voxelSize=voxel)
    points, triangles, quads = volume.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    points = np.asarray(points, dtype=np.float64) + origin
    quads, triangles = np.asarray(quads), np.asarray(triangles)
    if smooth > 0:
        points = _taubin_smooth(points, quads, triangles, iterations=smooth)
    mesh = _mesh_from_arrays(name, points, quads, triangles)
    drapes = [item for item in items if isinstance(item, Drape)]
    if drapes:
        depth = _sample(bare[0], origin, voxel, points)
        cover = np.clip(depth / (max(d.thick for d in drapes) * 0.35), 0.0, 1.0).astype(np.float32)
        attribute = mesh.attributes.new("drape", "FLOAT", "POINT")
        attribute.data.foreach_set("value", cover)
    data = bmesh.new()
    data.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(data, faces=list(data.faces))
    data.to_mesh(mesh)
    data.free()
    return mesh
