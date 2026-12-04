"""Closed, skinned mesh parts for ambient fauna: lofted tubes, feather slabs and sculpted masses.

Every shell is closed and outward-wound so the exported primitive passes the
two-manifold check (ART-003-I01). A part carries, per face corner, its local
texture coordinate and the name of the atlas region it is painted from; per
vertex it carries skin influences. Parts are merged into one mesh at the end.
"""

from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector


class Part:
    """Shells sharing one paint behaviour. Faces are triangles."""

    def __init__(self, smooth=True):
        self.verts = []
        self.weights = []
        self.tris = []
        self.uv = []  # per face: three part-local (u, v) in [0, 1]
        self.regions = []  # per face: atlas region key
        self.smooth = smooth

    def vertex(self, point, weights):
        self.verts.append(tuple(float(c) for c in point))
        self.weights.append(_normalized(weights))
        return len(self.verts) - 1

    def tri(self, a, b, c, uvs, region):
        self.tris.append((a, b, c))
        self.uv.append(tuple(tuple(float(x) for x in uv) for uv in uvs))
        self.regions.append(region)

    def quad(self, a, b, c, d, uvs, region):
        """Counter-clockwise quad a-b-c-d (seen from outside), split along a-c."""
        self.tri(a, b, c, (uvs[0], uvs[1], uvs[2]), region)
        self.tri(a, c, d, (uvs[0], uvs[2], uvs[3]), region)


def _normalized(weights):
    merged = {}
    for bone, weight in weights:
        if weight > 1e-4:
            merged[bone] = merged.get(bone, 0.0) + weight
    kept = sorted(merged.items(), key=lambda item: -item[1])[:4]
    total = sum(weight for _, weight in kept)
    return [(bone, weight / total) for bone, weight in kept]


def _frame(direction, hint):
    axis = Vector(direction).normalized()
    side = Vector(hint).cross(axis)
    if side.length < 1e-6:
        side = Vector((0.0, 0.0, 1.0)).cross(axis)
        if side.length < 1e-6:
            side = Vector((1.0, 0.0, 0.0)).cross(axis)
    side.normalize()
    return axis, side, axis.cross(side).normalized()


def loft(part, path, radii, sides, weight_of, region, up=(0.0, 0.0, 1.0), cap_tip=True, flatten=None):
    """A closed tube along `path` (list of points) with `radii` per station.

    `radii` entries are a radius or (radius_up, radius_across). A zero last
    radius ends in a single apex vertex (a claw or beak tip). `weight_of(t,
    point)` gives skin influences at arc fraction t. UVs: u around, v along.
    """
    points = [Vector(p) for p in path]
    lengths = [0.0]
    for first, second in zip(points, points[1:]):
        lengths.append(lengths[-1] + (second - first).length)
    total = max(lengths[-1], 1e-9)
    rings = []
    for index, point in enumerate(points):
        before = points[max(index - 1, 0)]
        after = points[min(index + 1, len(points) - 1)]
        axis, side, normal = _frame(after - before, up)
        radius = radii[index]
        r_up, r_across = (radius, radius) if not isinstance(radius, tuple) else radius
        t = lengths[index] / total
        if r_up <= 0.0:
            rings.append([part.vertex(point, weight_of(t, point))])
            continue
        ring = []
        for k in range(sides):
            angle = tau * k / sides
            offset = side * (cos(angle) * r_across) + normal * (sin(angle) * r_up)
            ring.append(part.vertex(point + offset, weight_of(t, point)))
        rings.append(ring)
    for index in range(len(rings) - 1):
        _bridge(part, rings[index], rings[index + 1], lengths[index] / total, lengths[index + 1] / total, region)
    _cap(part, rings[0], reverse=True, region=region, v=0.0)
    if len(rings[-1]) > 1:
        _cap(part, rings[-1], reverse=False, region=region, v=1.0)
    return rings


def _bridge(part, first, second, v0, v1, region):
    if len(second) == 1:
        apex = second[0]
        count = len(first)
        for k in range(count):
            a, b = first[k], first[(k + 1) % count]
            part.tri(a, b, apex, ((k / count, v0), ((k + 1) / count, v0), ((k + 0.5) / count, v1)), region)
        return
    count = len(first)
    for k in range(count):
        a, b = first[k], first[(k + 1) % count]
        c, d = second[(k + 1) % count], second[k]
        part.quad(a, b, c, d, ((k / count, v0), ((k + 1) / count, v0), ((k + 1) / count, v1), (k / count, v1)),
                  region)


def _cap(part, ring, reverse, region, v):
    if len(ring) < 3:
        return
    order = list(reversed(ring)) if reverse else list(ring)
    count = len(order)
    for k in range(1, count - 1):
        uvs = tuple((0.5 + 0.5 * cos(tau * j / count), v) for j in (0, k, k + 1))
        part.tri(order[0], order[k], order[k + 1], uvs, region)


def slab(part, spine, left, right, normal, thickness, weight_of, regions, lift=0.0):
    """A thin closed card (feather, wing membrane, ribbon) along a rachis `spine`.

    `left` and `right` are half-widths per station measured along `normal x
    direction` (left) and its opposite. `regions` = (top, under, edge): the
    top surface faces `normal`, the under surface the opposite way, and the
    rim faces use the edge region (painted transparent). UVs: u across from
    the right edge (0) to the left edge (1), v along from base (0) to tip (1).
    `lift` raises the whole card along `normal` (layering of overlapping cards).
    `weight_of(t, point)` returns one influence list, or a (right, left) pair.
    """
    points = [Vector(p) for p in spine]
    n = Vector(normal).normalized()
    count = len(points)
    lengths = [0.0]
    for first, second in zip(points, points[1:]):
        lengths.append(lengths[-1] + (second - first).length)
    total = max(lengths[-1], 1e-9)
    top, under = [], []
    half = thickness / 2.0
    for index, point in enumerate(points):
        before = points[max(index - 1, 0)]
        after = points[min(index + 1, count - 1)]
        direction = (after - before).normalized()
        across = n.cross(direction).normalized()
        t = lengths[index] / total
        weights = weight_of(t, point)
        # A (right, left) pair of influence lists lets a card shear between two joints across its width.
        edge_weights = weights if isinstance(weights, tuple) else (weights, weights)
        pair_top, pair_under = [], []
        for offset, influences in zip((-right[index], left[index]), edge_weights):
            base = point + across * offset + n * lift
            pair_top.append(part.vertex(base + n * half, influences))
            pair_under.append(part.vertex(base - n * half, influences))
        top.append(pair_top)
        under.append(pair_under)
    region_top, region_under, region_edge = regions
    for index in range(count - 1):
        v0, v1 = lengths[index] / total, lengths[index + 1] / total
        r0, l0 = top[index]
        r1, l1 = top[index + 1]
        part.quad(r0, r1, l1, l0, ((0.0, v0), (0.0, v1), (1.0, v1), (1.0, v0)), region_top)
        r0u, l0u = under[index]
        r1u, l1u = under[index + 1]
        part.quad(r0u, l0u, l1u, r1u, ((0.0, v0), (1.0, v0), (1.0, v1), (0.0, v1)), region_under)
        # Rims: the right edge then the left edge.
        part.quad(r0u, r1u, r1, r0, ((0.0, v0), (0.0, v1), (0.0, v1), (0.0, v0)), region_edge)
        part.quad(l0, l1, l1u, l0u, ((1.0, v0), (1.0, v1), (1.0, v1), (1.0, v0)), region_edge)
    r0, l0 = top[0]
    r0u, l0u = under[0]
    part.quad(r0, l0, l0u, r0u, ((0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 0.0)), region_edge)
    r1, l1 = top[-1]
    r1u, l1u = under[-1]
    part.quad(r1, r1u, l1u, l1, ((0.0, 1.0), (0.0, 1.0), (1.0, 1.0), (1.0, 1.0)), region_edge)


def feather(part, base, direction, length, width, normal, thickness, weights, regions, segments=1, curve=0.0,
            lift=0.0, taper=0.85):
    """One flight or contour feather as a slab; `curve` bends it along `normal` (m at the tip).

    `weights` is one influence list, or `fn(t)` giving influences at length fraction t (a feather whose
    base rides the arm and whose tip rides a fanning joint).
    """
    d = Vector(direction).normalized()
    n = Vector(normal).normalized()
    spine, left, right = [], [], []
    for index in range(segments + 1):
        t = index / segments
        spine.append(Vector(base) + d * (length * t) + n * (curve * t * t))
        half = width / 2.0 * (1.0 - (1.0 - taper) * t)
        left.append(half)
        right.append(half)
    weight_of = (lambda t, _p: weights(t)) if callable(weights) else (lambda t, _p: weights)
    slab(part, spine, left, right, n, thickness, weight_of, regions, lift=lift)


def ellipsoid(part, center, radii, weights, region, rings=6, segments=8, axis=None):
    """A closed UV sphere scaled to `radii` (x, y, z); used for eyes and small masses."""
    c = Vector(center)
    top = part.vertex(c + Vector((0.0, 0.0, radii[2])), weights)
    bottom = part.vertex(c - Vector((0.0, 0.0, radii[2])), weights)
    grid = []
    for i in range(1, rings):
        phi = pi * i / rings
        row = []
        for j in range(segments):
            theta = tau * j / segments
            offset = Vector((sin(phi) * cos(theta) * radii[0], sin(phi) * sin(theta) * radii[1], cos(phi) * radii[2]))
            row.append(part.vertex(c + offset, weights))
        grid.append(row)
    for j in range(segments):
        k = (j + 1) % segments
        u0, u1 = j / segments, (j + 1) / segments
        part.tri(top, grid[0][j], grid[0][k], ((u0, 1.0), (u0, 1 - 1 / rings), (u1, 1 - 1 / rings)), region)
        for i in range(rings - 2):
            v0, v1 = 1 - (i + 1) / rings, 1 - (i + 2) / rings
            part.quad(grid[i][j], grid[i + 1][j], grid[i + 1][k], grid[i][k], ((u0, v0), (u0, v1), (u1, v1), (u1, v0)),
                      region)
        part.tri(bottom, grid[-1][k], grid[-1][j], ((u0, 0.0), (u1, 1 / rings), (u0, 1 / rings)), region)


def from_blender(obj, weights, region):
    """Wrap a triangulated, UV-unwrapped Blender mesh (the sculpted body) as a part."""
    part = Part(smooth=True)
    mesh = obj.data
    for vertex, influence in zip(mesh.vertices, weights):
        part.vertex(tuple(vertex.co), influence)
    layer = mesh.uv_layers.active.data
    for polygon in mesh.polygons:
        indices = list(polygon.vertices)
        loops = list(polygon.loop_indices)
        uvs = [tuple(layer[index].uv) for index in loops]
        for k in range(1, len(indices) - 1):
            part.tri(indices[0], indices[k], indices[k + 1], (uvs[0], uvs[k], uvs[k + 1]), region)
    return part


def mirror_x(point):
    return Vector((-point[0], point[1], point[2]))


def triangle_count(parts):
    return sum(len(part.tris) for part in parts)


def stack(parts):
    """Concatenate parts: vertices (N, 3), triangles (M, 3), corner UVs (M, 3, 2), regions, smooth flags."""
    verts, weights, tris, uvs, regions, smooth = [], [], [], [], [], []
    for part in parts:
        offset = len(verts)
        verts.extend(part.verts)
        weights.extend(part.weights)
        tris.extend((a + offset, b + offset, c + offset) for a, b, c in part.tris)
        uvs.extend(part.uv)
        regions.extend(part.regions)
        smooth.extend([part.smooth] * len(part.tris))
    return (np.asarray(verts, dtype=np.float64), weights, np.asarray(tris, dtype=np.int64),
            np.asarray(uvs, dtype=np.float64), regions, smooth)
