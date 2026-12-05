"""Beard modules: layers of fur grown over the stubble region of the canonical face, plus the long and
braided beards' hanging parts (ART-016).

A beard is not a solid: it is several thin layers over the skin, the innermost a fraction of a millimetre
off it, each showing the hairs of the fur tile (`texture.fur_pixels`) that reach its height. Outer layers
cover less of the region, keep only the longer hairs and comb them further down, and the inner ones are
shaded by them; at each layer's border only the longest hairs remain. So the beard grows out of the skin's
own shadow (the `stubble.<id>` overlay layer under it) and its silhouette breaks into hair.

The layers cover the same area as the style's overlay layer (`face_marks.beard_regions`), evaluated at the
canonical's own vertices, so the module and its shadow agree. They follow the face's skin weights reduced
to the head, neck and upper back joints. The fur's UVs come from Blender's conformal unwrap of the region,
scaled to metres and turned so the hairs grow down the face.
"""

import bpy
import numpy as np
from mathutils import Vector

from .. import overlay_uv
from ..overlay import face_marks
from ..overlay.raster import face_coordinates
from .hair import braid, fur_lock
from .mesh import FUR, ModuleMesh
from .texture import FUR_TILE_M

JOINTS = ("head", "neck", "spine_03")
# Each style's fur depth at the middle of its region and its number of layers (LOD 0); a style may set its
# own `edge_band`, `shrink`, `threshold` and `ear_thinning`.
STYLES = {
    "short_boxed": {"thickness": 0.006, "layers": 5},
    "full": {"thickness": 0.010, "layers": 6},
    "long": {"thickness": 0.010, "layers": 6, "hang": 0.13},
    # Narrow styles: most of the region lies near its border, so the fade there is shorter and the outer
    # layers shrink less, or the style reads faint.
    "goatee": {"thickness": 0.006, "layers": 5, "edge_band": 0.2, "shrink": 0.35},
    "mustache": {"thickness": 0.0055, "layers": 5, "edge_band": 0.15, "shrink": 0.3},
    "mustache_chin": {"thickness": 0.0060, "layers": 5, "edge_band": 0.15, "shrink": 0.3},
    "chin_strap": {"thickness": 0.0045, "layers": 5},
    "braided": {"thickness": 0.010, "layers": 6, "braid": 0.12},
    # Sideburns lie wholly beside the ear, where the region is faint and other beards thin out.
    "sideburns": {"thickness": 0.0035, "layers": 4, "threshold": (0.3, 0.2), "ear_thinning": 0.0},
}
THRESHOLD = (0.5, 0.3)
EAR_THINNING = 0.6
LOD1_LAYERS = 2
# The innermost layer lies this far off the skin, each next one at least `LAYER_GAP_M` above the last.
ROOT_LIFT_M = 0.0004
LAYER_GAP_M = 0.0003
# Each layer is a closed slab this thin (the validator welds positions at 10 micrometres).
SKIN_M = 0.00006
# Share of the way from the region's threshold to its peak the outermost layer's border climbs.
SHRINK = 0.55
# Vertex shade of the innermost and outermost layer: inner hairs lie in their neighbours' shadow.
SHADE = (0.40, 0.95)
# Fur alpha (the length class a layer keeps) of the innermost and outermost layer; toward a layer's border
# it falls to `EDGE_DENSITY` of that over `EDGE_BAND` of the way in from it.
DENSITY = (1.0, 0.72)
EDGE_DENSITY = 0.6
EDGE_BAND = 0.35
# Outer layers show hairs rooted higher up: tile shift per metre of the layer's height.
COMB = 0.9
# Tile shift between successive layers (golden-ratio steps, so no two layers line up): one tile has hairs on
# about half its area, and layers sampling it at the same place stacked on the same hairs, so a close camera
# saw skin through every gap. Shifted, the layers fill each other's gaps into a dense growth.
LAYER_SHIFT = (0.618034, 0.381966)
# A long beard's hanging mass: its core this far inside the outline, and the fur layers over it.
HANG_DEPTH_M = 0.012
# The hanging mass's core: hair in deep shadow, so the lighter hairs of its fur stand out over it.
HANG_CORE_SHADE = 0.45
# Fur on the hanging mass runs down it in hairs a few centimetres long (tile across, along).
HANG_TILE_M = (0.04, 0.16)
HANG_LAYERS = 4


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
    """Drop triangles at vertices where the boundary passes twice, so a layer's rim stays two-manifold."""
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


def _whole(triangles, strength, threshold):
    """`_clip`'s result keeping whole triangles inside the region (the coarse LOD, whose budget the cut's
    extra triangles would break and where its staircase cannot be seen)."""
    kept = triangles[strength[triangles].min(axis=1) >= threshold]
    used = np.unique(kept)
    index = {int(v): k for k, v in enumerate(used)}
    return np.vectorize(index.get)(kept).reshape(-1, 3), [(int(v), int(v), 0.0) for v in used]


def _unwrap(points, triangles):
    """Per welded vertex of `triangles`, (u, v) in metres: Blender's conformal unwrap of the patch, scaled to
    the patch's own area and turned so +v runs up the face."""
    used = np.unique(triangles)
    local = np.searchsorted(used, triangles)
    mesh = bpy.data.meshes.new("beard_unwrap")
    mesh.from_pydata(points[used].tolist(), [], local.tolist())
    obj = bpy.data.objects.new("beard_unwrap", mesh)
    bpy.context.collection.objects.link(obj)
    for other in bpy.context.view_layer.objects:
        other.select_set(False)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="CONFORMAL", margin=0.0)
    bpy.ops.object.mode_set(mode="OBJECT")
    flat = np.zeros((len(used), 2))
    data = mesh.uv_layers.active.data
    for loop in mesh.loops:
        flat[loop.vertex_index] = data[loop.index].uv
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    solid = points[used]
    # The unwrap packs separate islands (two sideburns) at their own scale and turn: settle each alone.
    for island in _islands(local, len(used)):
        tris = local[island[local].all(axis=1)]
        area = 0.5 * np.linalg.norm(np.cross(solid[tris[:, 1]] - solid[tris[:, 0]],
                                             solid[tris[:, 2]] - solid[tris[:, 0]]), axis=1).sum()
        e1, e2 = flat[tris[:, 1]] - flat[tris[:, 0]], flat[tris[:, 2]] - flat[tris[:, 0]]
        piece = flat[island] * np.sqrt(area / max(0.5 * np.abs(e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]).sum(), 1e-12))
        # Turn the island so height grows along +v: the least-squares gradient of z over it points up.
        (a, b, _), *_ = np.linalg.lstsq(np.c_[piece, np.ones(len(piece))], solid[island, 2], rcond=None)
        turn = np.pi / 2 - np.arctan2(b, a)
        rotation = np.array(((np.cos(turn), -np.sin(turn)), (np.sin(turn), np.cos(turn))))
        flat[island] = piece @ rotation.T
    return dict(zip(used.tolist(), flat))


def _islands(triangles, count):
    """Boolean vertex masks of the connected pieces of `triangles` (vertices 0..count-1)."""
    label = np.arange(count)
    while True:
        lowest = label[triangles].min(axis=1)
        before = label.copy()
        for k in range(3):
            np.minimum.at(label, triangles[:, k], lowest)
        label = label[label]
        if np.array_equal(label, before):
            break
    return [label == root for root in np.unique(label)]


def _layer(m, lod, strength, chosen, sources, flat, level, peak, heights, spec):
    """One fur layer: a thin closed slab `heights` (lowest, full) off the skin over `chosen`, its hairs
    thinning out toward its border and its shade and alpha those of its place in the stack (`level` from
    0 inner to 1 outer). Toward the ear it sinks to its lowest height, still clear of the layer below."""
    welded_points = lod.points[lod.weld]
    welded_normals = lod.vertex_normals(lod.points)[lod.weld]
    a, b, t = (np.array(column) for column in zip(*sources))
    t = t.astype(float)[:, None]
    points = welded_points[a] * (1 - t) + welded_points[b] * t
    normals = welded_normals[a] * (1 - t) + welded_normals[b] * t
    normals /= np.linalg.norm(normals, axis=1, keepdims=True)
    reach = strength[a] * (1 - t[:, 0]) + strength[b] * t[:, 0]
    face = face_coordinates(points)
    inward = np.clip((reach - spec["floor"]) / max(peak - spec["floor"], 1e-6), 0.0, 1.0)
    thin = 1 - spec.get("ear_thinning", EAR_THINNING) * np.clip((np.abs(face[:, 0]) - 0.60) / 0.14, 0, 1)
    lift = heights[0] + (heights[1] - heights[0]) * thin
    uv_a = np.array([flat[int(v)] for v in a])
    uv_b = np.array([flat[int(v)] for v in b])
    shift = np.mod(np.array(LAYER_SHIFT) * spec["index"], 1.0)
    tile = (uv_a * (1 - t) + uv_b * t + np.array((0.0, COMB)) * lift[:, None]) / FUR_TILE_M + shift
    shade = SHADE[0] + (SHADE[1] - SHADE[0]) * level ** 0.8
    density = DENSITY[0] + (DENSITY[1] - DENSITY[0]) * level
    edge = np.clip(inward / spec.get("edge_band", EDGE_BAND), 0, 1)
    alpha = density * (EDGE_DENSITY + (1 - EDGE_DENSITY) * edge * edge * (3 - 2 * edge))
    used = np.unique(chosen)
    outer = {i: Vector(points[i] + normals[i] * lift[i]) for i in used}
    inner = {i: Vector(points[i] + normals[i] * (lift[i] - SKIN_M)) for i in used}
    uv = {i: tuple(tile[i]) for i in used}
    color = {i: (shade, shade, shade, float(alpha[i])) for i in used}
    skins = {}
    for i in used:
        ia, ib, ti = sources[i]
        skins[i] = _blend(_skin(lod.influences[lod.weld[ia]]), _skin(lod.influences[lod.weld[ib]]), ti)
    m.slab(outer, inner, chosen.tolist(), _boundary(chosen), uv, skins, color, material=FUR)


def fur(m, lod, region, spec, threshold, layers, clip=True):
    """The beard's fur layers over the face where `region` reaches `threshold`."""
    weld = lod.welded
    strength = np.zeros(len(lod.weld))
    np.maximum.at(strength, weld, region)
    tris = weld[lod.triangles]
    face_tiles = (lod.tiles[lod.triangles] == "face").all(axis=1)
    tris = tris[face_tiles & (tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])]
    patch = tris[strength[tris].max(axis=1) >= threshold]
    if not len(patch):
        return
    flat = _unwrap(lod.points[lod.weld], patch)
    peak = max(float(strength[np.unique(patch)].max()), threshold + 0.05)
    thickness = spec["thickness"]
    for k in range(layers):
        level = k / max(layers - 1, 1)
        floor = threshold + (peak - threshold) * spec.get("shrink", SHRINK) * level ** 1.3
        chosen, sources = (_clip if clip else _whole)(patch, strength, floor)
        chosen = _without_pinches(chosen)
        if not len(chosen):
            continue
        lowest = ROOT_LIFT_M + k * LAYER_GAP_M
        height = lowest + (thickness - ROOT_LIFT_M - (layers - 1) * LAYER_GAP_M) * level ** 0.9
        _layer(m, lod, strength, chosen, sources, flat, level, peak, (lowest, height),
               {**spec, "floor": floor, "index": k})


def chin_point(lod, region):
    """The lowest front point of the beard region, where long beards hang from."""
    front = (region > 0.5) & (np.abs(lod.points[:, 0]) < 0.012) & lod.region("face")
    if not front.any():
        return None
    candidates = lod.points[front]
    return Vector(candidates[np.argmin(candidates[:, 2] + 0.6 * candidates[:, 1])])


def hang(m, ctx, start, length, lod_level):
    """A long beard's hanging mass: under the whole chin and jaw, deep enough at the top to reach back to the
    throat, narrowing down the chest to a point: a fur lock (`hair.fur_lock`) whose hairs, centimetres long,
    run down it, so it reads as hair falling from the chin."""
    steps = 5 if lod_level else 9
    outline = []
    for j in range(steps):
        s = j / (steps - 1)
        depth = 0.022 * (1 - 0.70 * s) + 0.004
        centre = start + Vector((0.0, 0.016 * (1 - s) - 0.010 * s, 0.004 - length * s))
        if s > 0.25:
            centre = ctx.lean(ctx.clear(centre, depth + 0.002), depth + 0.002, 0.5)
        width = 0.042 * (1 - 0.80 * s ** 1.1) + 0.004
        outline.append((centre, width, depth))

    sides = 6 if lod_level else 12
    fur_lock(m, [(c, w, d, [("head", 1.0)]) for c, w, d in outline], sides, 1 if lod_level else HANG_LAYERS,
             HANG_DEPTH_M, tile=HANG_TILE_M, core=HANG_CORE_SHADE, shade=SHADE, outer_density=DENSITY[1])


def build(ctx, style, lod_level, matches=None, model=None):
    """The beard module of one style for one LOD."""
    spec = STYLES[style]
    lod = ctx.lod
    surface = VertexSurface(lod, matches, model)
    region, _ = face_marks.beard_regions(surface)[style]
    m = ModuleMesh()
    # The distant canonical is coarse: a looser threshold keeps thin regions (a mustache) visible.
    threshold = spec.get("threshold", THRESHOLD)[1 if lod_level else 0]
    fur(m, lod, region, spec, threshold, LOD1_LAYERS if lod_level else spec["layers"], clip=not lod_level)
    start = chin_point(lod, region)
    if start is not None and "hang" in spec:
        hang(m, ctx, start, spec["hang"], lod_level)
    if start is not None and "braid" in spec:
        path = [ctx.clear(start + Vector((0.0, -0.014 - 0.012 * s, -spec["braid"] * s)), 0.012)
                for s in np.linspace(0, 1, 16)]
        braid(m, path, 0.015, lod_level)
    return m
