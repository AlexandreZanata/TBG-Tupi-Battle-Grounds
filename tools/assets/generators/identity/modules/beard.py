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
from .texture import FRINGE_V, SOLID_FROM_V

JOINTS = ("head", "neck", "spine_03")
INSET_M = 0.0010
# The slab's outer surface clears the skin by this much where it thins out at the contour.
EDGE_LIFT_M = 0.0004
# Share of the way from the contour to the region's peak over which the UVs climb the strand tips.
EDGE_BAND = 0.30
# Face-frame box round the mouth (|X| below, H between) where no tuft roots: they hung over the lips.
MOUTH_CLEAR = (0.46, (6.40, 6.86))
# Slab thickness at the middle of each style's region, and how many strand tufts break its surface (fewer
# since the slab's border ends in strand tips itself).
STYLES = {
    "short_boxed": {"thickness": 0.006, "tufts": 20},
    "full": {"thickness": 0.010, "tufts": 24},
    "long": {"thickness": 0.011, "tufts": 12, "hang": 0.13},
    "goatee": {"thickness": 0.006, "tufts": 10},
    "mustache": {"thickness": 0.0045, "tufts": 10},
    "mustache_chin": {"thickness": 0.0055, "tufts": 12},
    "chin_strap": {"thickness": 0.0040, "tufts": 0},
    "braided": {"thickness": 0.010, "tufts": 14, "braid": 0.12},
    # Sideburns lie wholly beside the ear, where the region is faint and other beards thin out.
    "sideburns": {"thickness": 0.0028, "tufts": 0, "threshold": (0.3, 0.2), "ear_thinning": 0.0},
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


def _blend(a, b, t):
    """Skin influences between two vertices' lists, `t` of the way to `b`."""
    weights = {}
    for share, influences in ((1 - t, a), (t, b)):
        for name, weight in influences:
            weights[name] = weights.get(name, 0.0) + share * weight
    total = sum(weights.values())
    return [(name, weight / total) for name, weight in weights.items() if weight > 0]


def _boundary(triangles):
    """Directed edges of `triangles` whose reverse no triangle uses."""
    edges = {(a, b) for t in triangles for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))}
    return [edge for edge in edges if (edge[1], edge[0]) not in edges]


def _without_pinches(triangles):
    """Drop triangles at vertices where the boundary passes twice, so the slab's rim stays two-manifold."""
    for _ in range(8):
        if not len(triangles):
            break
        starts = np.bincount([a for a, _ in _boundary(triangles)] or [0], minlength=int(triangles.max()) + 1)
        pinched = np.flatnonzero(starts > 1)
        if not len(pinched):
            break
        triangles = triangles[~np.isin(triangles, pinched).any(axis=1)]
    return triangles


def _clip(triangles, strength, threshold):
    """The part of `triangles` where `strength` reaches `threshold`, cut along that iso-line instead of along
    whole triangles (whose staircase showed as a jagged beard border). Returns triangles over a new point
    table and, per point, its source edge (a, b, t): t of the way from welded vertex a to b."""
    index, sources, out = {}, [], []

    def point(a, b, t):
        key = (a, a) if a == b else (min(a, b), max(a, b))
        if key not in index:
            if a > b:
                a, b, t = b, a, 1 - t
            index[key] = len(sources)
            sources.append((a, b, t))
        return index[key]

    for tri in triangles:
        inside = [strength[v] >= threshold for v in tri]
        if not any(inside):
            continue
        polygon = []
        for k in range(3):
            a, b = tri[k], tri[(k + 1) % 3]
            if inside[k]:
                polygon.append(point(a, a, 0.0))
            if inside[k] != inside[(k + 1) % 3]:
                # Kept off the corners: a crossing on a corner would weld into a zero-area triangle.
                t = float(np.clip((threshold - strength[a]) / (strength[b] - strength[a]), 0.06, 0.94))
                polygon.append(point(a, b, t))
        out += [[polygon[0], polygon[k], polygon[k + 1]] for k in range(1, len(polygon) - 1)]
    return np.array(out, dtype=int).reshape(-1, 3), sources


def slab(m, lod, region, thickness, threshold=0.5, ear_thinning=EAR_THINNING, clip=True):
    """The closed beard slab over the face where `region` reaches `threshold`, cut along that contour.

    Its thickness grows from almost nothing at the contour to full where the region peaks, and its UVs run
    from the bottom of the texture's strand tips (`FRINGE_V`) at the contour inward, so the border breaks
    up into hair over the stubble shadow instead of ending in a wall. Without `clip` (the distant LOD, where
    the staircase cannot be seen and the cut's extra triangles would break its budget) only whole triangles
    inside the region are kept."""
    weld = lod.welded
    strength = np.zeros(len(lod.weld))
    np.maximum.at(strength, weld, region)
    tris = weld[lod.triangles]
    face_tiles = (lod.tiles[lod.triangles] == "face").all(axis=1)
    tris = tris[face_tiles & (tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])]
    if not clip:
        tris = tris[strength[tris].min(axis=1) >= threshold]
    chosen, sources = _clip(tris, strength, threshold)
    chosen = _without_pinches(chosen)
    if not len(chosen):
        return []
    welded_points = lod.points[lod.weld]
    welded_normals = lod.vertex_normals(lod.points)[lod.weld]
    a, b, t = (np.array(column) for column in zip(*sources))
    t = t.astype(float)[:, None]
    points = welded_points[a] * (1 - t) + welded_points[b] * t
    normals = welded_normals[a] * (1 - t) + welded_normals[b] * t
    normals /= np.linalg.norm(normals, axis=1, keepdims=True)
    level = strength[a] * (1 - t[:, 0]) + strength[b] * t[:, 0]
    face = face_coordinates(points)
    used = np.unique(chosen)
    # Thin at the contour and toward the ear, full where the region peaks (the chin and jaw, or the middle
    # of a sideburn, whose region the face-front fade keeps faint).
    peak = max(float(level[used].max()), threshold + 0.05)
    inward = np.clip((level - threshold) / (peak - threshold), 0.0, 1.0)
    grow = inward ** 0.7
    grow *= 1 - ear_thinning * np.clip((np.abs(face[:, 0]) - 0.60) / 0.14, 0, 1)
    edge_v = FRINGE_V * np.clip(inward / EDGE_BAND, 0, 1)
    body_v = SOLID_FROM_V + 0.80 * np.clip((face[:, 1] - 5.9) / 2.0, 0, 1)
    outer = {i: Vector(points[i] + normals[i] * (EDGE_LIFT_M + thickness * grow[i])) for i in used}
    inner = {i: Vector(points[i] - normals[i] * INSET_M) for i in used}
    # A small wobble of u with height breaks the strand tips along borders that run up and down (sideburns).
    across = np.clip((face[:, 0] + 0.8) / 1.6 + 0.02 * np.sin(face[:, 1] * 37.0), 0, 1)
    uv = {i: (0.5 + 0.5 * float(across[i]),
              float(edge_v[i] if inward[i] < EDGE_BAND else body_v[i])) for i in used}
    skins = {}
    for i in used:
        ia, ib, ti = sources[i]
        skins[i] = _blend(_skin(lod.influences[lod.weld[ia]]), _skin(lod.influences[lod.weld[ib]]), ti)
    m.slab(outer, inner, chosen.tolist(), _boundary(chosen), uv, skins)
    return [(outer[i], Vector(normals[i]), skins[i], face[i]) for i in used if grow[i] > 0.5]


def _near_mouth(face):
    """A site whose down-combed tuft would cross the lips: the mustache and the corners of the mouth."""
    return abs(face[0]) < MOUTH_CLEAR[0] and MOUTH_CLEAR[1][0] < face[1] < MOUTH_CLEAR[1][1]


def tufts(m, sites, count, length, rng):
    """Strand-card tufts rooted in the slab, combed down and slightly outward; none around the mouth, where
    they hung over the lips."""
    sites = [site for site in sites if not _near_mouth(site[3])]
    if not sites or not count:
        return
    picks = rng.choice(len(sites), size=min(count, len(sites)), replace=False)
    for index in picks:
        root, normal, skin, _ = sites[index]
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
    """A long beard's hanging mass: under the whole chin and jaw, deep enough at the top to reach back to the
    throat, narrowing down the chest to a point of strand tips, with strand cards over it."""
    steps = 5 if lod_level else 9
    stations = []
    for j in range(steps):
        s = j / (steps - 1)
        depth = 0.022 * (1 - 0.70 * s) + 0.004
        centre = start + Vector((0.0, 0.016 * (1 - s) - 0.010 * s, 0.004 - length * s))
        if s > 0.25:
            centre = ctx.lean(ctx.clear(centre, depth + 0.002), depth + 0.002, 0.5)
        width = 0.026 * (1 - 0.78 * s ** 1.2) + 0.004
        stations.append((centre, width, depth, [("head", 1.0)]))
    m.tube(stations, 6 if lod_level else 10, v_span=(0.88, 0.0))
    if lod_level:
        return
    for k in range(16):
        across = rng.uniform(-1.0, 1.0)
        s0 = rng.uniform(0.05, 0.55)
        path = []
        for s in (s0, s0 + 0.2, s0 + 0.4, min(1.08, s0 + 0.62)):
            j = min(steps - 1, s * (steps - 1))
            low, high = int(j), min(steps - 1, int(j) + 1)
            f = j - low
            centre = Vector(stations[low][0]).lerp(Vector(stations[high][0]), f)
            width = stations[low][1] * (1 - f) + stations[high][1] * f
            depth = stations[low][2] * (1 - f) + stations[high][2] * f
            path.append(centre + Vector((across * width * 0.85, -depth * 0.9 * (1 - across * across) ** 0.5, 0.0)))
        m.tube([(p, w, 0.0015, [("head", 1.0)]) for p, w in zip(path, (0.005, 0.009, 0.007, 0.003))], 3, card=True)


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
    sites = slab(m, lod, region, spec["thickness"], threshold, spec.get("ear_thinning", EAR_THINNING),
                 clip=not lod_level)
    if not lod_level:
        tufts(m, sites, spec["tufts"], 0.010 + 1.2 * spec["thickness"], rng)
    start = chin_point(lod, region)
    if start is not None and "hang" in spec:
        hang(m, ctx, start, spec["hang"], lod_level, rng)
    if start is not None and "braid" in spec:
        path = [ctx.clear(start + Vector((0.0, -0.014 - 0.012 * s, -spec["braid"] * s)), 0.012)
                for s in np.linspace(0, 1, 16)]
        braid(m, path, 0.015, lod_level)
    return m
