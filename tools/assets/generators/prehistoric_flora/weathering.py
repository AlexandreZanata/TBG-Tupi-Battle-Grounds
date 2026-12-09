"""Climate weathering shared by the Seamless Frontier families: snow, hoarfrost, char and dust.

Painters work on a family `Canvas` after the botanical layers are drawn: hoarfrost rimes
the silhouette margins of leaves, char blackens tissue and dust bleaches it. Snow is an
opaque atlas tile carried by closed "pillow" shells that rest on branches, crowns and logs,
so the snow reads from every side and sways with the part it lies on.
"""

from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector

from . import canvas as cv
from .growth import UP

SNOW = np.asarray((0.86, 0.89, 0.93), np.float32)
SNOW_SHADE = np.asarray((0.62, 0.70, 0.82), np.float32)
RIME = np.asarray((0.80, 0.85, 0.90), np.float32)
CHAR = np.asarray((0.045, 0.040, 0.037), np.float32)
ASH = np.asarray((0.42, 0.40, 0.38), np.float32)
DUST = np.asarray((0.62, 0.52, 0.40), np.float32)


def _box_slices(c, box):
    n = c.n
    return slice(int(box[1] * n), int(box[3] * n)), slice(int(box[0] * n), int(box[2] * n))


def paint_snow(c, box, seed, crust=0.5):
    """Opaque settled snow: wind-packed drifts, sparkling grains and cool blue hollows."""
    rows, cols = _box_slices(c, box)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    rng = np.random.default_rng(seed)
    size = max(h, w)
    broad = cv.fbm(rng, size, 3, octaves=3)[:h, :w]
    drift = cv.fbm(rng, size, 8, octaves=3, stretch=0.35)[:h, :w]
    grain = cv.fbm(rng, size, 64, octaves=2)[:h, :w]
    height = 0.6 * broad + 0.3 * drift + 0.06 * grain + crust * 0.05 * (grain > 0.7)
    shade = np.clip((0.62 - height) * 1.6, 0.0, 1.0)[..., None]
    rgb = SNOW * (1.0 - 0.45 * shade) + SNOW_SHADE * 0.45 * shade
    rgb = rgb * (0.96 + 0.08 * grain[..., None])
    c.rgb[rows, cols] = np.clip(rgb, 0.0, 1.0)
    c.height[rows, cols] = height * 0.04
    c.rough[rows, cols] = 0.62 - 0.12 * (grain > 0.72)
    c.alpha[rows, cols] = 1.0


def margin_mask(c, width_px=3):
    """0..1 band just inside every painted silhouette (leaf margins, needle tips)."""
    inside = (c.alpha > 0.5).astype(np.float32)
    eroded = cv.blur(inside, max(1, width_px))
    return np.clip((1.0 - eroded) * 2.2, 0.0, 1.0) * inside


def hoarfrost(c, amount, seed, box=None):
    """Rime on margins and tips plus a pale bloom over the whole tissue (cold-hardened leaves)."""
    if amount <= 0.0:
        return
    rng = np.random.default_rng(seed)
    rim = margin_mask(c, 2)
    speck = cv.fbm(rng, c.n, 90, octaves=2)
    crystals = np.clip((speck - 0.62) * 4.0, 0.0, 1.0) * (c.alpha > 0.5)
    mask = np.clip(rim * 0.6 + crystals * 0.35, 0.0, 1.0) * amount
    bloom = np.full(mask.shape, 0.07 * amount, np.float32)
    if box is not None:
        keep = np.zeros_like(mask)
        rows, cols = _box_slices(c, box)
        keep[rows, cols] = 1.0
        mask *= keep
        bloom *= keep
    rgb = c.rgb * (1.0 - bloom[..., None]) + RIME * bloom[..., None]
    c.rgb = np.clip(rgb * (1 - mask[..., None]) + RIME * mask[..., None], 0.0, 1.0)
    c.height = c.height + 0.004 * mask
    c.rough = c.rough * (1 - mask) + 0.5 * mask


def scorch(c, amount, seed, box=None, ember=0.0):
    """Blacken tissue toward charcoal from the margins inward; `ember` keeps rust-brown cores."""
    if amount <= 0.0:
        return
    rng = np.random.default_rng(seed)
    blotch = cv.fbm(rng, c.n, 10, octaves=3)
    rim = margin_mask(c, 4)
    burn = np.clip(amount * (0.55 + 0.9 * blotch) + rim * amount, 0.0, 1.0)
    if box is not None:
        keep = np.zeros_like(burn)
        rows, cols = _box_slices(c, box)
        keep[rows, cols] = 1.0
        burn *= keep
    core = np.asarray((0.30, 0.14, 0.06), np.float32)
    target = CHAR * (1.0 - ember) + core * ember
    c.rgb = np.clip(c.rgb * (1.0 - burn[..., None]) + target * burn[..., None], 0.0, 1.0)
    c.rough = np.clip(c.rough * (1 - burn) + 0.85 * burn, 0.0, 1.0)


def dust(c, amount, seed):
    """Sun-bleached, dust-dulled tissue of arid plants."""
    if amount <= 0.0:
        return
    rng = np.random.default_rng(seed)
    patch = cv.fbm(rng, c.n, 14, octaves=3)[..., None]
    grey = c.rgb.mean(axis=-1, keepdims=True)
    dull = c.rgb * (1.0 - 0.45 * amount) + grey * 0.45 * amount
    c.rgb = np.clip(dull * (1.0 - 0.25 * amount * patch) + DUST * 0.25 * amount * patch, 0.0, 1.0)
    c.rough = np.clip(c.rough + 0.08 * amount, 0.0, 1.0)


# Geometry -----------------------------------------------------------------------------------
def pillow(mesh, points, widths, thicks, tile, bends, sides=8, flutter=0.0, sag=0.35):
    """A closed snow (or moss) pillow resting on top of a polyline.

    Each ring is an ellipse in the plane across the path: `widths[i]` to the sides and
    `thicks[i]` upward; the underside is flattened by `sag` so the pillow hugs its support.
    The ends close in fans. UVs spread over `tile.box` (the tile is uniform texture).
    """
    pts = [Vector(p) for p in points]
    count = len(pts)
    if count < 2:
        return
    u0, v0, u1, v1 = tile.box if hasattr(tile, "box") else tile
    jit = mesh.jitter()
    rings = []
    normals = {}
    for i, p in enumerate(pts):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, count - 1)]
        t = (b - a)
        t = t.normalized() if t.length > 1e-6 else Vector((1.0, 0.0, 0.0))
        side = t.cross(UP)
        side = side.normalized() if side.length > 1e-4 else Vector((0.0, 1.0, 0.0))
        up = side.cross(t).normalized()
        if up.z < 0.0:
            up, side = -up, -side
        ring = []
        for k in range(sides):
            ang = tau * k / sides
            lift = sin(ang)
            lift = lift if lift > 0.0 else lift * sag
            vertex = mesh.vert(p + side * cos(ang) * widths[i] + up * lift * thicks[i] + jit)
            normal = side * cos(ang) / max(widths[i], 1e-4) + up * sin(ang) / max(thicks[i] * (1 if lift > 0 else sag), 1e-4)
            normals[vertex] = normal.normalized()
            ring.append(vertex)
        rings.append(ring)

    def uv(i, k):
        return (u0 + (u1 - u0) * (0.06 + 0.88 * k / sides), v0 + (v1 - v0) * (0.06 + 0.88 * i / (count - 1)))

    for i in range(count - 1):
        wa, wb = (bends[i], flutter), (bends[i + 1], flutter)
        for k in range(sides):
            kn = (k + 1) % sides
            tri = (rings[i][k], rings[i + 1][k], rings[i + 1][kn])
            mesh.tri(tri, (uv(i, k), uv(i + 1, k), uv(i + 1, k + 1)), (wa, wb, wb), [normals[v] for v in tri])
            tri = (rings[i][k], rings[i + 1][kn], rings[i][kn])
            mesh.tri(tri, (uv(i, k), uv(i + 1, k + 1), uv(i, k + 1)), (wa, wb, wa), [normals[v] for v in tri])
    centre = ((u0 + u1) * 0.5, (v0 + v1) * 0.5)
    for end, outward in ((0, (pts[0] - pts[1]).normalized()), (count - 1, (pts[-1] - pts[-2]).normalized())):
        tip = mesh.vert(pts[end] + outward * widths[end] * 0.6 + UP * thicks[end] * 0.2 + jit)
        normals[tip] = (outward + UP * 0.3).normalized()
        wind = (bends[end], flutter)
        for k in range(sides):
            kn = (k + 1) % sides
            tri = (rings[end][k], rings[end][kn], tip) if end == 0 else (rings[end][kn], rings[end][k], tip)
            uvs = (uv(end, k), uv(end, k + 1), centre) if end == 0 else (uv(end, k + 1), uv(end, k), centre)
            mesh.tri(tri, uvs, (wind, wind, wind), [(normals[v] + outward * 0.6).normalized() for v in tri])


def dome(mesh, centre, radius, height, tile, bend=0.0, sides=9, rings=3, squash=(1.0, 1.0), sink=0.04, wobble=0.12,
         phase=0.0, yaw=0.0):
    """A closed, slightly irregular mound (snow cap, moss cushion) standing on `centre`.

    `squash` stretches the footprint along its local x/y axes, turned by `yaw` about Z.
    """
    c = Vector(centre)
    cy, sy = cos(yaw), sin(yaw)
    u0, v0, u1, v1 = tile.box if hasattr(tile, "box") else tile
    jit = mesh.jitter()
    loops = []
    for j in range(rings):
        f = j / rings
        r = radius * cos(f * pi / 2) ** 0.8
        z = height * sin(f * pi / 2) - (sink if j == 0 else 0.0)
        ring = []
        for k in range(sides):
            ang = tau * k / sides
            irregular = 1.0 + wobble * sin(ang * 3.0 + phase) * (1.0 - f) + 0.5 * wobble * cos(ang * 5.0 + phase * 2)
            lx, ly = cos(ang) * r * squash[0] * irregular, sin(ang) * r * squash[1] * irregular
            ring.append(mesh.vert(c + Vector((lx * cy - ly * sy, lx * sy + ly * cy, z)) + jit))
        loops.append(ring)
    top = mesh.vert(c + Vector((0.0, 0.0, height)) + jit)
    bottom = mesh.vert(c + Vector((0.0, 0.0, -sink * 1.5)) + jit)

    span = Vector((radius * squash[0], radius * squash[1], max(height, 1e-4)))

    def normal(vertex):
        rel = vertex.co - c
        lx, ly = rel.x * cy + rel.y * sy, -rel.x * sy + rel.y * cy
        nx, ny = lx / span.x ** 2, ly / span.y ** 2
        n = Vector((nx * cy - ny * sy, nx * sy + ny * cy, max(rel.z, 0.0) / span.z ** 2))
        return n.normalized() if n.length > 1e-9 else UP.copy()

    def uv(ang, f):
        r = 0.46 * (1.0 - f)
        return ((u0 + u1) * 0.5 + (u1 - u0) * r * cos(ang), (v0 + v1) * 0.5 + (v1 - v0) * r * sin(ang))

    wind = (bend, 0.0)
    for j in range(rings):
        f0, f1 = j / rings, (j + 1) / rings
        for k in range(sides):
            kn = (k + 1) % sides
            a0, a1 = tau * k / sides, tau * (k + 1) / sides
            if j == rings - 1:
                tri = (loops[j][k], loops[j][kn], top)
                mesh.tri(tri, (uv(a0, f0), uv(a1, f0), uv(0.0, 1.0)), (wind,) * 3, [normal(v) for v in tri])
                continue
            tri = (loops[j][k], loops[j][kn], loops[j + 1][kn])
            mesh.tri(tri, (uv(a0, f0), uv(a1, f0), uv(a1, f1)), (wind,) * 3, [normal(v) for v in tri])
            tri = (loops[j][k], loops[j + 1][kn], loops[j + 1][k])
            mesh.tri(tri, (uv(a0, f0), uv(a1, f1), uv(a0, f1)), (wind,) * 3, [normal(v) for v in tri])
    for k in range(sides):
        kn = (k + 1) % sides
        mesh.tri((loops[0][kn], loops[0][k], bottom), (uv(tau * (k + 1) / sides, 0.0), uv(tau * k / sides, 0.0),
                                                       uv(0.0, 1.0)), (wind,) * 3, [-UP, -UP, -UP])
