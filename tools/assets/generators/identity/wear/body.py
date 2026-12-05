"""The canonical body a wear module is fitted to: regions by dominant joint, sections, clearance, fabric
relaxation, and the body's anchors and skin weights (ART-017 Fit).

Everything works in the survivor's reference space (`space.Lod`: +Z up, front -Y, the body's left +X),
the space every identity module is authored in before it is exported in the canonical's mesh space.
"""

from math import cos, pi, sin

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

from ..body_targets import _barycentric
from ..modules import context
from ..targets import ANCHOR_SKIP_TILES, HEAD_ANCHOR_Z
from . import catalog


def _kd(points, indices):
    tree = KDTree(len(indices))
    for index in indices:
        tree.insert(Vector(points[index]), int(index))
    tree.balance()
    return tree


class Body:
    def __init__(self, level):
        self.level = level
        self.ctx = context.Canonical(level)
        lod = self.lod = self.ctx.lod
        self.ground = lod.ground
        self.points = lod.points
        self.normals = lod.vertex_normals(lod.points)
        self.dominant = np.array([max(inf, key=lambda item: item[1])[0] if inf else "root"
                                  for inf in lod.influences])
        self.joints = {name: Vector(p) for name, p in zip(lod.joint_names, lod.rest_joints)}
        usable = ~lod.region(*ANCHOR_SKIP_TILES)
        self.usable = usable
        self.kd_body = _kd(lod.points, np.flatnonzero(usable))
        self.kd_head = _kd(lod.points, np.flatnonzero(usable & lod.region("face")))
        keep = usable[lod.triangles].all(axis=1)
        self.skin_triangles = lod.triangles[keep]
        self.skin_tree = BVHTree.FromPolygons([Vector(p) for p in lod.points], self.skin_triangles.tolist())
        self.full = self.ctx.tree
        self._regions = {}

    # --- Regions -------------------------------------------------------------------------------------

    def region(self, *joints):
        """BVH of the triangles whose three vertices are dominated by `joints` (exact joint names)."""
        key = tuple(sorted(joints))
        if key not in self._regions:
            inside = np.isin(self.dominant, key) & self.usable
            mask = inside[self.lod.triangles].all(axis=1)
            triangles = self.lod.triangles[mask].tolist()
            self._regions[key] = BVHTree.FromPolygons([Vector(p) for p in self.points], triangles)
        return self._regions[key]

    def hidden(self, regions):
        """Joint names of the ART-017 hidden regions listed."""
        return tuple(joint for region in regions for joint in catalog.HIDDEN[region])

    def joint(self, name):
        return self.joints[name].copy()

    # --- Queries -------------------------------------------------------------------------------------

    def cast(self, origin, direction, tree, reach=0.6):
        """(distance from `origin`, point, outward normal) of the outermost surface met by a ray from
        `origin + direction * reach` back toward `origin`, or None."""
        direction = Vector(direction).normalized()
        hit, normal, _, travelled = tree.ray_cast(Vector(origin) + direction * reach, -direction, reach)
        if hit is None:
            return None
        normal = normal if normal.dot(direction) > 0 else -normal
        return reach - travelled, hit, normal

    def section(self, center, u, v, count, tree, reach=0.5, fallback=0.08):
        """Body radii around `center` in the plane of unit vectors `u` (angle 0) and `v` (angle pi/2),
        cast from outside inward. Misses (arm or leg openings of a region) are filled around the ring."""
        center, u, v = Vector(center), Vector(u), Vector(v)
        angles = np.array([2 * pi * k / count for k in range(count)])
        radii = np.full(count, np.nan)
        for k, angle in enumerate(angles):
            hit = self.cast(center, u * cos(angle) + v * sin(angle), tree, reach)
            if hit is not None:
                radii[k] = hit[0]
        return fill_ring(radii, fallback), angles

    def nearest(self, point, tree=None):
        """(location, outward normal, signed distance) of the nearest surface point."""
        location, normal, _, distance = (tree or self.full).find_nearest(Vector(point))
        if location is None:
            return None
        outside = (Vector(point) - location).dot(normal) >= 0
        return location, normal, distance if outside else -distance

    def clear(self, point, margin, tree=None):
        """Push a point out of the body (or `tree`) until it keeps `margin` from the surface."""
        found = self.nearest(point, tree)
        if found is None:
            return Vector(point)
        location, normal, distance = found
        if distance >= margin:
            return Vector(point)
        return location + normal.normalized() * margin

    def fit(self, point, offset, tree=None, snug=0.0):
        """Place a point at `offset` above the nearest surface; `snug` (0..1) also pulls loose points in."""
        found = self.nearest(point, tree)
        if found is None:
            return Vector(point)
        location, normal, distance = found
        if distance < offset:
            return location + normal.normalized() * offset
        return Vector(point) + (location + normal.normalized() * offset - Vector(point)) * snug

    def relax(self, grid, offsets, tree, iterations=12, wrap=True, snug=0.35, smooth=0.5, pin=()):
        """Fabric relaxation of a (rows, cols, 3) grid: Laplacian smoothing between projections to `offsets`
        (scalar or (rows, cols)) above `tree`. Rows in `pin` keep their positions."""
        grid = np.array(grid, dtype=float)
        offsets = np.broadcast_to(np.asarray(offsets, dtype=float), grid.shape[:2])
        for _ in range(iterations):
            grid = laplacian(grid, smooth, wrap, pin)
            for r in range(grid.shape[0]):
                if r in pin:
                    continue
                for c in range(grid.shape[1]):
                    grid[r, c] = tuple(self.fit(grid[r, c], offsets[r, c], tree, snug))
        return grid

    def push_out(self, grid, margin, tree=None):
        """Every grid point at least `margin` outside the body (or `tree`)."""
        grid = np.array(grid, dtype=float)
        flat = grid.reshape(-1, 3)
        for i in range(len(flat)):
            flat[i] = tuple(self.clear(flat[i], margin, tree))
        return grid

    # --- Anchors and skin ----------------------------------------------------------------------------

    def anchor(self, point, head=False):
        """The canonical vertex a module point copies its displacement from (ART-016 rule)."""
        tree = self.kd_head if head and point[2] > HEAD_ANCHOR_Z else self.kd_body
        return tree.find(Vector(point))[1]

    def skin_at(self, point):
        """{joint: weight} of the body at its nearest skin point (barycentric blend of the triangle)."""
        location, _, index, _ = self.skin_tree.find_nearest(Vector(point))
        corners = self.skin_triangles[index]
        weights = _barycentric(np.array(location), self.points[corners])
        blend = {}
        for corner, share in zip(corners, weights):
            for name, weight in self.lod.influences[corner]:
                name = catalog.DROPPED.get(name, name)
                blend[name] = blend.get(name, 0.0) + max(float(share), 0.0) * weight
        return blend


def fill_ring(radii, fallback):
    """Fill NaN entries of a periodic sequence by linear interpolation between valid neighbours."""
    radii = np.array(radii, dtype=float)
    valid = np.flatnonzero(~np.isnan(radii))
    if len(valid) == 0:
        return np.full(len(radii), fallback)
    count = len(radii)
    positions = np.concatenate((valid - count, valid, valid + count))
    values = np.tile(radii[valid], 3)
    return np.interp(np.arange(count), positions, values)


def laplacian(grid, factor, wrap, pin=()):
    """One Laplacian step on a (rows, cols, 3) grid. Border rows smooth along themselves, border columns of
    an open grid along themselves, and the corners of an open grid stay."""
    left = np.roll(grid, 1, axis=1)
    right = np.roll(grid, -1, axis=1)
    if not wrap:
        left[:, 0], right[:, -1] = grid[:, 0], grid[:, -1]
    up = np.concatenate((grid[:1], grid[:-1]), axis=0)
    down = np.concatenate((grid[1:], grid[-1:]), axis=0)
    average = (left + right + up + down) / 4.0
    along = (left + right) / 2.0
    average[0], average[-1] = along[0], along[-1]
    if not wrap:
        across = (up + down) / 2.0
        average[1:-1, 0], average[1:-1, -1] = across[1:-1, 0], across[1:-1, -1]
        for row, col in ((0, 0), (0, -1), (-1, 0), (-1, -1)):
            average[row, col] = grid[row, col]
    out = grid + (average - grid) * factor
    for row in pin:
        out[row] = grid[row]
    return out
