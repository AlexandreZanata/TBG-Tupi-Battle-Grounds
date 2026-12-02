"""Hunter's Bags (Bolsas de Cacador): 3D leather satchel and explorer frontier pack.

Two closed-shell equipment assets rendered both as 3D inventory icons (256x256
studio portraits) and as valid equipment GLBs under the 800-triangle budget:
- `bag_hunter_satchel`: 6-slot frontier leather satchel with brass buckles,
  bone toggle clasp, side ammo pouch, and stitched shoulder strap.
- `bag_explorer_pack`: 12-slot reinforced frontier explorer pack with waxed
  canvas body, saddle-leather trim, rolled Tupi-patterned bedroll, and twin
  buckled side pouches.
"""

from math import cos, sin, tau

import bmesh
import numpy as np
from mathutils import Vector

from generators.sculpt.bake import linear

TEX_SIZE = 512
NORMAL_STRENGTH = 2.4

REGIONS = {
    "leather": (0.00, 0.50, 0.50, 1.00),
    "canvas": (0.50, 0.50, 1.00, 1.00),
    "strap": (0.00, 0.00, 0.38, 0.50),
    "brass": (0.38, 0.00, 0.68, 0.50),
    "trim": (0.68, 0.00, 1.00, 0.50),
}


class BagBuilder:
    """Accumulates closed manifold shells with atlas UVs inside [0, 1]."""

    def __init__(self):
        self.mesh = bmesh.new()
        self.uv = self.mesh.loops.layers.uv.new("UVMap")
        self._index = 0

    def _jitter(self):
        self._index += 1
        k = self._index
        return Vector((
            ((k * 29) % 13 - 6) * 0.00011,
            ((k * 43) % 13 - 6) * 0.00011,
            ((k * 61) % 13 - 6) * 0.00011,
        ))

    def _uv_box(self, region):
        u0, v0, u1, v1 = REGIONS[region]
        pad = 0.012
        return u0 + pad, v0 + pad, u1 - pad, v1 - pad

    def _face(self, verts, uvs):
        face = self.mesh.faces.new(verts)
        for loop, uv in zip(face.loops, uvs):
            loop[self.uv].uv = uv
        return face

    def tube(self, rings, region, closed_loop=False):
        u0, v0, u1, v1 = self._uv_box(region)
        jitter = self._jitter()
        count, sides = len(rings), len(rings[0])
        verts = [[self.mesh.verts.new(Vector(p) + jitter) for p in ring] for ring in rings]
        spans = count if closed_loop else count - 1
        for i in range(spans):
            a, b = verts[i], verts[(i + 1) % count]
            for j in range(sides):
                k = (j + 1) % sides
                uvs = [
                    (u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * i / spans),
                    (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * i / spans),
                    (u0 + (u1 - u0) * (j + 1) / sides, v0 + (v1 - v0) * (i + 1) / spans),
                    (u0 + (u1 - u0) * j / sides, v0 + (v1 - v0) * (i + 1) / spans),
                ]
                self._face([a[j], a[k], b[k], b[j]], uvs)
        if not closed_loop:
            center = ((u0 + u1) * 0.5, (v0 + v1) * 0.5)
            self._face(list(reversed(verts[0])), [center] * sides)
            self._face(list(verts[-1]), [center] * sides)

    def box(self, x0, x1, y0, y1, z0, z1, region):
        rings = [
            [Vector((x0, y0, z0)), Vector((x1, y0, z0)), Vector((x1, y0, z1)), Vector((x0, y0, z1))],
            [Vector((x0, y1, z0)), Vector((x1, y1, z0)), Vector((x1, y1, z1)), Vector((x0, y1, z1))],
        ]
        self.tube(rings, region)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh


def _rounded_xy(z, rx, ry, x0=0.0, y0=0.0, sides=8):
    """Soft squircle ring for supple leather pouches."""
    out = []
    for k in range(sides):
        a = tau * k / sides
        ca, sa = cos(a), sin(a)
        sx = (1.0 if ca >= 0 else -1.0) * (abs(ca) ** 0.72)
        sy = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.72)
        out.append(Vector((x0 + sx * rx, y0 + sy * ry, z)))
    return out


def _cylinder_x(x_start, x_end, y0, z0, ry, rz, sides=8, bulge=1.08):
    rings = []
    for t in (0.0, 0.25, 0.5, 0.75, 1.0):
        x = x_start + (x_end - x_start) * t
        s = 1.0 + (bulge - 1.0) * sin(t * 3.14159265)
        rings.append([
            Vector((x, y0 + cos(tau * k / sides) * ry * s, z0 + sin(tau * k / sides) * rz * s))
            for k in range(sides)
        ])
    return rings


def _strap_loop(build, pts, width, thick, region):
    rings = []
    for idx, p in enumerate(pts):
        p0 = pts[max(0, idx - 1)]
        p1 = pts[min(len(pts) - 1, idx + 1)]
        along = (p1 - p0).normalized()
        side = Vector((1.0, 0.0, 0.0))
        if abs(along.dot(side)) > 0.85:
            side = Vector((0.0, 1.0, 0.0))
        norm = along.cross(side).normalized()
        side = norm.cross(along).normalized()
        rings.append([
            p - side * width - norm * thick,
            p + side * width - norm * thick,
            p + side * width + norm * thick,
            p - side * width + norm * thick,
        ])
    build.tube(rings, region)


def satchel_mesh():
    """6-slot rustic leather Hunter's Satchel (`bag_hunter_satchel`, <= 720 tris)."""
    build = BagBuilder()
    # Supple rounded leather main pouch body (width 0.30 m, depth 0.12 m, height 0.26 m).
    body_stations = (
        (-0.125, 0.128, 0.052),
        (-0.085, 0.148, 0.064),
        (0.010, 0.152, 0.066),
        (0.095, 0.142, 0.058),
        (0.125, 0.130, 0.048),
    )
    build.tube([_rounded_xy(z, rx, ry, sides=8) for z, rx, ry in body_stations], "leather")

    # Curved overlapping top flap cascading over the front (-Y) face.
    flap_pts = (
        Vector((0.0, 0.054, 0.105)),
        Vector((0.0, 0.020, 0.140)),
        Vector((0.0, -0.045, 0.134)),
        Vector((0.0, -0.074, 0.082)),
        Vector((0.0, -0.077, 0.010)),
        Vector((0.0, -0.072, -0.036)),
    )
    _strap_loop(build, flap_pts, width=0.142, thick=0.011, region="leather")

    # Decorative woven Tupi trim band across the front flap lip.
    build.box(-0.136, 0.136, -0.089, -0.074, -0.022, 0.008, "trim")

    # Twin vertical saddle-leather buckle straps + burnished brass buckles on front.
    for sx in (-0.076, 0.076):
        strap = (
            Vector((sx, 0.064, 0.060)),
            Vector((sx, 0.025, 0.149)),
            Vector((sx, -0.050, 0.143)),
            Vector((sx, -0.087, 0.076)),
            Vector((sx, -0.088, -0.090)),
        )
        _strap_loop(build, strap, width=0.017, thick=0.007, region="strap")
        build.box(sx - 0.024, sx + 0.024, -0.099, -0.082, -0.058, -0.018, "brass")

    # Central bone toggle clasp on the flap edge.
    build.tube(_cylinder_x(-0.026, 0.026, -0.092, -0.036, 0.010, 0.010, sides=6), "trim")

    # Side hunter's powder/ammo pouch on +X flank.
    side_stations = (
        (-0.095, 0.034, 0.036),
        (-0.020, 0.042, 0.044),
        (0.055, 0.036, 0.038),
    )
    build.tube([_rounded_xy(z, rx, ry, x0=0.168, y0=-0.002, sides=6) for z, rx, ry in side_stations], "strap")
    build.box(0.148, 0.194, -0.048, -0.034, 0.010, 0.032, "brass")

    # Brass D-rings & arched leather shoulder carry strap rising over the bag.
    for sx in (-0.154, 0.154):
        build.box(sx - 0.014, sx + 0.014, -0.018, 0.018, 0.090, 0.126, "brass")
    carry_arch = (
        Vector((-0.156, 0.0, 0.118)),
        Vector((-0.142, 0.006, 0.215)),
        Vector((-0.075, 0.010, 0.278)),
        Vector((0.0, 0.012, 0.295)),
        Vector((0.075, 0.010, 0.278)),
        Vector((0.142, 0.006, 0.215)),
        Vector((0.156, 0.0, 0.118)),
    )
    _strap_loop(build, carry_arch, width=0.018, thick=0.007, region="strap")
    return build.finish()


def explorer_pack_mesh():
    """12-slot reinforced frontier Explorer Pack (`bag_explorer_pack`, <= 780 tris)."""
    build = BagBuilder()
    # Tall structured waxed-canvas expedition backpack body (0.34 m W x 0.18 m D x 0.42 m H).
    pack_stations = (
        (-0.205, 0.148, 0.078),
        (-0.145, 0.168, 0.092),
        (0.010, 0.172, 0.095),
        (0.145, 0.160, 0.088),
        (0.195, 0.145, 0.076),
    )
    build.tube([_rounded_xy(z, rx, ry, sides=8) for z, rx, ry in pack_stations], "canvas")

    # Reinforced dark leather base boot.
    boot_stations = (
        (-0.212, 0.156, 0.084),
        (-0.135, 0.176, 0.098),
        (-0.105, 0.174, 0.095),
    )
    build.tube([_rounded_xy(z, rx, ry, sides=8) for z, rx, ry in boot_stations], "leather")

    # Heavy leather storm flap & Tupi woven band.
    flap_pts = (
        Vector((0.0, 0.080, 0.165)),
        Vector((0.0, 0.025, 0.214)),
        Vector((0.0, -0.068, 0.206)),
        Vector((0.0, -0.105, 0.140)),
        Vector((0.0, -0.108, 0.045)),
        Vector((0.0, -0.102, -0.005)),
    )
    _strap_loop(build, flap_pts, width=0.162, thick=0.012, region="leather")
    build.box(-0.154, 0.154, -0.120, -0.104, 0.006, 0.036, "trim")

    # Twin front expedition buckle straps + heavy brass buckles.
    for sx in (-0.084, 0.084):
        strap = (
            Vector((sx, 0.092, 0.115)),
            Vector((sx, 0.025, 0.224)),
            Vector((sx, -0.076, 0.215)),
            Vector((sx, -0.118, 0.130)),
            Vector((sx, -0.118, -0.170)),
        )
        _strap_loop(build, strap, width=0.018, thick=0.008, region="strap")
        build.box(sx - 0.025, sx + 0.025, -0.130, -0.112, -0.035, 0.008, "brass")

    # Front lower expedition utility pocket with brass clasp.
    pocket = (
        (-0.150, 0.092, 0.036),
        (-0.085, 0.100, 0.042),
        (-0.042, 0.090, 0.035),
    )
    build.tube([_rounded_xy(z, rx, ry, y0=-0.112, sides=6) for z, rx, ry in pocket], "leather")
    build.box(-0.024, 0.024, -0.158, -0.140, -0.078, -0.052, "brass")

    # Twin buckled side pouches (flint, rations, flasks).
    for sign in (-1.0, 1.0):
        side_pouch = (
            (-0.135, 0.038, 0.050),
            (-0.035, 0.046, 0.056),
            (0.055, 0.038, 0.048),
        )
        build.tube([_rounded_xy(z, rx, ry, x0=sign * 0.190, y0=-0.005, sides=6) for z, rx, ry in side_pouch], "leather")
        build.box(sign * 0.190 - 0.018, sign * 0.190 + 0.018, -0.066, -0.052, -0.015, 0.012, "brass")

    # Rolled woven frontier bedroll strapped across the top of the pack!
    build.tube(_cylinder_x(-0.182, 0.182, 0.010, 0.258, 0.054, 0.054, sides=8, bulge=1.05), "trim")
    for sx in (-0.105, 0.105):
        build.tube(_cylinder_x(sx - 0.016, sx + 0.016, 0.010, 0.258, 0.061, 0.061, sides=8, bulge=1.0), "strap")
        build.box(sx - 0.018, sx + 0.018, -0.058, -0.042, 0.244, 0.272, "brass")

    return build.finish()


def _rgb(appearance, key):
    return np.array([linear(appearance[f"{key}_{c}"]) for c in ("r", "g", "b")])


def _noise(rng, size, scale):
    cells = max(2, size // scale)
    grid = rng.random((cells + 1, cells + 1))
    t = np.linspace(0.0, cells, size, endpoint=False)
    i = t.astype(int)
    f = t - i
    f = f * f * (3.0 - 2.0 * f)
    r0 = grid[i][:, i] * (1.0 - f)[None, :] + grid[i][:, i + 1] * f[None, :]
    r1 = grid[i + 1][:, i] * (1.0 - f)[None, :] + grid[i + 1][:, i + 1] * f[None, :]
    return r0 * (1.0 - f)[:, None] + r1 * f[:, None]


def paint(appearance, seed):
    """Procedural 512 px PBR atlas (Color, Normal, ORM) for Hunter's Bags."""
    rng = np.random.default_rng(seed)
    size = TEX_SIZE
    color = np.zeros((size, size, 3))
    height = np.zeros((size, size))
    rough = np.full((size, size), 0.72)
    metal = np.zeros((size, size))

    def sl(name):
        u0, v0, u1, v1 = REGIONS[name]
        return slice(int(v0 * size), int(v1 * size)), slice(int(u0 * size), int(u1 * size))

    # Rich saddle-stitched chestnut leather
    for region, key, r_val in (("leather", "leather", 0.56), ("strap", "strap", 0.50)):
        rs, cs = sl(region)
        h, w = rs.stop - rs.start, cs.stop - cs.start
        v, u = np.mgrid[0:h, 0:w]
        tone = _rgb(appearance, key)
        grain = _noise(rng, max(h, w), 8)[:h, :w]
        mottle = _noise(rng, max(h, w), 48)[:h, :w]
        out = tone[None, None, :] * (0.86 + 0.20 * mottle[..., None]) * (0.95 + 0.08 * grain[..., None])
        edge = np.minimum(np.minimum(u, w - 1 - u), np.minimum(v, h - 1 - v))
        out *= np.clip(0.74 + edge / 26.0, 0.74, 1.0)[..., None]
        stitches = ((np.abs(u - 12) <= 1) | (np.abs(u - (w - 13)) <= 1)) & ((v // 6) % 2 == 0)
        out[stitches] = _rgb(appearance, "trim") * 0.92
        color[rs, cs] = out
        height[rs, cs] = 0.25 * grain - 0.55 * stitches
        rough[rs, cs] = r_val - 0.06 * mottle

    # Waxed expedition canvas weave
    rs, cs = sl("canvas")
    h, w = rs.stop - rs.start, cs.stop - cs.start
    v, u = np.mgrid[0:h, 0:w]
    tone = _rgb(appearance, "canvas")
    weave = (((u // 2) % 2) ^ ((v // 2) % 2)).astype(float)
    wear = _noise(rng, max(h, w), 36)[:h, :w]
    color[rs, cs] = tone[None, None, :] * (0.90 + 0.14 * wear[..., None]) * (0.95 + 0.06 * weave[..., None])
    height[rs, cs] = 0.28 * weave + 0.15 * wear
    rough[rs, cs] = 0.86

    # Burnished antique frontier brass hardware
    rs, cs = sl("brass")
    h, w = rs.stop - rs.start, cs.stop - cs.start
    tone = _rgb(appearance, "brass")
    scuff = _noise(rng, max(h, w), 14)[:h, :w]
    color[rs, cs] = tone[None, None, :] * (0.84 + 0.24 * scuff[..., None])
    height[rs, cs] = 0.18 * scuff
    rough[rs, cs] = 0.28 + 0.14 * scuff
    metal[rs, cs] = 0.92

    # Woven Tupi geometric trim & bone accents
    rs, cs = sl("trim")
    h, w = rs.stop - rs.start, cs.stop - cs.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "trim")
    accent = _rgb(appearance, "accent")
    dark = _rgb(appearance, "strap") * 0.45
    out = np.broadcast_to(base, (h, w, 3)).copy()
    stripe = (v < 16) | (v > h - 17)
    out[stripe] = accent
    period = 32.0
    du = np.abs(((u + period * 0.5) % period) - period * 0.5)
    dv = np.abs(v - h * 0.5)
    diam = (du + dv) < 16.0
    out[diam] = accent
    out[diam & ((du + dv) > 11.0)] = dark
    weave = (((u // 2) % 2) ^ ((v // 2) % 2)).astype(float)
    out *= (0.94 + 0.06 * weave)[..., None]
    color[rs, cs] = out
    height[rs, cs] = 0.30 * weave + 0.22 * diam
    rough[rs, cs] = 0.88

    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * NORMAL_STRENGTH
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * NORMAL_STRENGTH
    nrm = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    nrm /= np.linalg.norm(nrm, axis=-1, keepdims=True)
    normal = np.concatenate((nrm * 0.5 + 0.5, np.ones((size, size, 1))), axis=-1)
    color_rgba = np.concatenate((np.clip(color, 0.0, 1.0), np.ones((size, size, 1))), axis=-1)
    orm = np.stack((np.ones((size, size)), np.clip(rough, 0.15, 0.98), metal, np.ones((size, size))), axis=-1)
    return color_rgba, normal, orm
