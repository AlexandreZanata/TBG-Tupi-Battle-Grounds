"""Beard modules: a closed slab grown over the stubble region of the canonical face, plus tufts and the
long and braided beards' hanging parts (ART-016).

The slab covers the same area as the style's `stubble.<id>` overlay layer (`face_marks.beard_regions`),
evaluated at the canonical's own vertices, so the module and its shadow agree. It follows the face's
skin weights reduced to the head, neck and upper back joints.
"""

from math import pi, sin

import numpy as np
from mathutils import Vector

from .. import overlay_uv
from ..overlay import face_marks
from ..overlay.raster import face_coordinates
from .hair import braid, horizontal, rng_for
from .mesh import ModuleMesh

JOINTS = ("head", "neck", "spine_03")
INSET_M = 0.0010
# Slab thickness at the middle of each style's region, and how many strand tufts break its surface.
STYLES = {
    "short_boxed": {"thickness": 0.006, "tufts": 26},
    "full": {"thickness": 0.010, "tufts": 34},
    "long": {"thickness": 0.011, "tufts": 30, "hang": 0.13},
    "goatee": {"thickness": 0.006, "tufts": 12},
    "mustache": {"thickness": 0.0045, "tufts": 10},
    "mustache_chin": {"thickness": 0.0055, "tufts": 12},
    "chin_strap": {"thickness": 0.0040, "tufts": 0},
    "braided": {"thickness": 0.010, "tufts": 24, "braid": 0.12},
    # Sideburns lie wholly beside the ear, where the region is faint and other beards thin out.
    "sideburns": {"thickness": 0.0040, "tufts": 0, "threshold": (0.3, 0.2), "ear_thinning": 0.0},
}
THRESHOLD = (0.5, 0.3)
EAR_THINNING = 0.6


class VertexSurface:
    """Per-vertex stand-in for `raster.Surface`, so the overlay's beard regions evaluate at vertices."""

    def __init__(self, lod, matches=None, model=None):
        self.point = lod.points
        self.face = face_coordinates(lod.points)
        if matches is not None:
            self.face[matches.head] = model.points[matches.head_model]
        self.theta = overlay_uv.head_angle(lod.points[:, 0], lod.points[:, 1])
        self.head = lod.region("face")


def _skin(influences):
    kept = [(name, weight) for name, weight in influences if name in JOINTS]
    total = sum(weight for _, weight in kept)
    return [(name, weight / total) for name, weight in kept] if total > 0 else [("head", 1.0)]


def _boundary(triangles):
    """Directed edges of `triangles` whose reverse no triangle uses."""
    edges = {(a, b) for t in triangles for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))}
    return [edge for edge in edges if (edge[1], edge[0]) not in edges]


def _without_pinches(triangles):
    """Drop triangles at vertices where the boundary passes twice, so the slab's rim stays two-manifold."""
    for _ in range(8):
        starts = np.bincount([a for a, _ in _boundary(triangles)] or [0], minlength=int(triangles.max()) + 1)
        pinched = np.flatnonzero(starts > 1)
        if not len(pinched):
            break
        triangles = triangles[~np.isin(triangles, pinched).any(axis=1)]
    return triangles


def slab(m, lod, region, thickness, threshold=0.5, ear_thinning=EAR_THINNING):
    """The closed beard slab over welded canonical triangles whose corners all lie in `region`."""
    weld = lod.welded
    strength = np.zeros(len(lod.weld))
    np.maximum.at(strength, weld, region)
    tris = weld[lod.triangles]
    face_tiles = (lod.tiles[lod.triangles] == "face").all(axis=1)
    chosen = tris[face_tiles & (strength[tris].min(axis=1) > threshold)]
    chosen = _without_pinches(chosen[(chosen[:, 0] != chosen[:, 1]) & (chosen[:, 1] != chosen[:, 2])
                                     & (chosen[:, 0] != chosen[:, 2])])
    if not len(chosen):
        return []
    points = lod.points[lod.weld]
    normals = lod.vertex_normals(lod.points)[lod.weld]
    used = np.unique(chosen)
    face = face_coordinates(points)
    # Thin at the region's edge and toward the ear, full where the region peaks (the chin and jaw, or the
    # middle of a sideburn, whose region the face-front fade keeps faint).
    peak = max(float(strength[used].max()), 0.5)
    grow = np.clip((strength / peak - 0.5) / 0.45, 0.06, 1.0) ** 0.8
    grow *= 1 - ear_thinning * np.clip((np.abs(face[:, 0]) - 0.60) / 0.14, 0, 1)
    outer = {i: Vector(points[i] + normals[i] * thickness * grow[i]) for i in used}
    inner = {i: Vector(points[i] - normals[i] * INSET_M) for i in used}
    uv = {i: (0.5 + 0.5 * float(np.clip((face[i, 0] + 0.8) / 1.6, 0, 1)),
              0.85 * float(np.clip((face[i, 1] - 5.9) / 2.0, 0, 1))) for i in used}
    skin = {i: _skin(lod.influences[lod.weld[i]]) for i in used}
    m.slab(outer, inner, chosen.tolist(), _boundary(chosen), uv, skin)
    return [(outer[i], Vector(normals[i]), skin[i]) for i in used if grow[i] > 0.5]


def tufts(m, sites, count, length, rng):
    """Strand-card tufts rooted on the slab, combed down and slightly outward."""
    if not sites or not count:
        return
    picks = rng.choice(len(sites), size=min(count, len(sites)), replace=False)
    for index in picks:
        root, normal, skin = sites[index]
        down = (Vector((0.0, 0.0, -1.0)) - normal * normal.dot(Vector((0.0, 0.0, -1.0)))).normalized()
        span = length * rng.uniform(0.8, 1.3)
        path = [root - normal * 0.0015 + (down * span * s + normal * 0.0015 * sin(pi * s)) for s in (0.0, 0.35, 0.7, 1.0)]
        widths = (0.006, 0.011, 0.009, 0.004)
        stations = [(p, w, 0.0012, skin) for p, w in zip(path, widths)]
        m.tube(stations, 3, axis=tuple(horizontal(float(np.arctan2(root.x, 0.004 - root.y)))), card=True)


def chin_point(lod, region):
    """The lowest front point of the beard region, where long beards hang from."""
    front = (region > 0.5) & (np.abs(lod.points[:, 0]) < 0.012) & lod.region("face")
    if not front.any():
        return None
    candidates = lod.points[front]
    return Vector(candidates[np.argmin(candidates[:, 2] + 0.6 * candidates[:, 1])])


def hang(m, ctx, start, length, lod_level, rng):
    """A long beard's tapered hanging mass from under the chin down over the chest."""
    steps = 5 if lod_level else 8
    stations = []
    for j in range(steps):
        s = j / (steps - 1)
        depth = 0.013 * (1 - 0.6 * s) + 0.003
        point = ctx.clear(start + Vector((0.0, -0.010 - 0.022 * s, -length * s)), depth + 0.004)
        width = 0.034 * (1 - 0.75 * s ** 1.4) + 0.004
        stations.append((point, width, depth, [("head", 1.0)]))
    m.tube(stations, 6 if lod_level else 8)
    if lod_level:
        return
    for k in range(10):
        offset = Vector((rng.uniform(-0.028, 0.028), -0.02, -rng.uniform(0.02, length * 0.7)))
        root = start + offset
        path = [root + Vector((0.0, -0.004 * s, -0.05 * s)) for s in (0.0, 0.4, 0.8, 1.0)]
        m.tube([(p, w, 0.0015, [("head", 1.0)]) for p, w in zip(path, (0.005, 0.008, 0.006, 0.002))], 3, card=True)


def build(ctx, style, lod_level, matches=None, model=None):
    """The beard module of one style for one LOD."""
    spec = STYLES[style]
    lod = ctx.lod
    surface = VertexSurface(lod, matches, model)
    region, _ = face_marks.beard_regions(surface)[style]
    m = ModuleMesh()
    rng = rng_for(style)
    # The distant canonical is coarse: a looser threshold keeps thin regions (a mustache) visible.
    threshold = spec.get("threshold", THRESHOLD)[1 if lod_level else 0]
    sites = slab(m, lod, region, spec["thickness"], threshold, spec.get("ear_thinning", EAR_THINNING))
    if not lod_level:
        tufts(m, sites, spec["tufts"], 0.016 + 1.5 * spec["thickness"], rng)
    start = chin_point(lod, region)
    if start is not None and "hang" in spec:
        hang(m, ctx, start, spec["hang"], lod_level, rng)
    if start is not None and "braid" in spec:
        path = [ctx.clear(start + Vector((0.0, -0.014 - 0.012 * s, -spec["braid"] * s)), 0.012)
                for s in np.linspace(0, 1, 16)]
        braid(m, path, 0.012, lod_level)
    return m
