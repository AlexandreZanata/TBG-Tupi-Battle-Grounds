"""Closed-shell masonry primitives in the game frame with world-scaled atlas UVs.

Points are (x, y, z) in the glTF/game frame: x to the side, y up, z forward (north at
yaw 0). Blender receives (x, -z, y). Every primitive is a closed, outward-wound shell;
faces larger than a region's tile are split on tile multiples so the tileable masonry
keeps its scale, and each face samples its region from its own origin.
"""

from math import acos, ceil, cos, pi, sin, sqrt, tau

import bmesh
from mathutils import Vector

from generators.outpost_kit.builder import OutpostBuilder

from .atlas import REGIONS, TILE_M

ALIASES = {"stone": "ashlar", "slate": "basalt", "pitch": "soot", "amber": "fire", "leather": "hide",
           "linen": "cloth", "ochre": "banner_ochre", "madder": "banner_madder", "teal": "banner_teal",
           "patina": "bronze", "sign": "planks"}
MARGIN = 1.5 / 1024


def region_of(name):
    return ALIASES.get(name, name)


def tile_of(name):
    return TILE_M.get(region_of(name), 1.0)


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _len(a):
    return sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])


def _lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)


def splits(length, tile):
    """Cut positions from 0 to `length` on multiples of `tile` (always both ends)."""
    count = max(1, ceil(length / tile - 1e-6))
    return [min(length, tile * i) for i in range(count)] + [length]


class Mason(OutpostBuilder):
    """Accumulates shells in one BMesh; `lod` 0..3 selects the detail the models emit.

    Kits with their own atlas subclass it and override REGIONS, TILES and ALIASES.
    """

    REGIONS = REGIONS
    TILES = TILE_M
    ALIASES = ALIASES

    def __init__(self, lod=0, mirror=False, origin=(0.0, 0.0, 0.0)):
        super().__init__()
        self.lod = lod
        self.close = lod == 0
        self.middle = lod <= 1
        self.far = lod >= 3
        self.mirror = mirror
        self.origin = origin
        self.used = set()
        # Far levels map each tile over a larger span: fewer tile splits, same trims; the
        # masonry scale change is below a texel at the distances those levels draw.
        self.tile_scale = {0: 1.0, 1: 1.0, 2: 2.0}.get(lod, 3.0)

    def region(self, name):
        return self.ALIASES.get(name, name)

    def tile(self, region):
        return self.TILES.get(self.region(region), 1.0) * self.tile_scale

    # --- coordinates and UVs -------------------------------------------------------------
    def to_blender(self, p):
        x, y, z = p[0] - self.origin[0], p[1] - self.origin[1], p[2] - self.origin[2]
        if self.mirror:
            x = -x
        return Vector((x, -z, y))

    def _map_uv(self, region, s, t):
        u0, v0, u1, v1 = self.REGIONS[self.region(region)]
        s = min(1.0, max(0.0, s))
        t = min(1.0, max(0.0, t))
        return (u0 + MARGIN + (u1 - u0 - 2 * MARGIN) * s, v0 + MARGIN + (v1 - v0 - 2 * MARGIN) * t)

    def face(self, verts, uvs, region):
        """One face from shared BMVerts with tile-space (s, t) coordinates."""
        self.used.add(self.region(region))
        return self._face(verts, [self._map_uv(region, s, t) for s, t in uvs])

    def verts(self, points):
        jitter = self._jitter()
        return [self.mesh.verts.new(self.to_blender(p) + jitter) for p in points]

    # --- generic shells ------------------------------------------------------------------
    def sheet(self, rows, region, closed_u=False, cap=True, tile=None):
        """Grid of points rows[i][j] joined into quads; open ends capped with n-gons.

        Rows run along the sweep; columns around the profile. UVs take each quad's own
        edge lengths over the region tile, so masonry keeps its world scale.
        """
        tile = tile or self.tile(region[0] if isinstance(region, (list, tuple)) else region)
        grid = [self.verts(row) for row in rows]
        n = len(rows[0])
        cols = n if closed_u else n - 1
        regions = region if isinstance(region, (list, tuple)) else [region] * n
        for i in range(len(rows) - 1):
            for j in range(cols):
                k = (j + 1) % n
                a, b, c, d = rows[i][j], rows[i][k], rows[i + 1][k], rows[i + 1][j]
                reg = regions[j]
                t_reg = self.tile(reg) if isinstance(region, (list, tuple)) else tile
                # A quad longer than its tile compresses the texture instead of clamping it.
                du = min(1.0, max(_len(_sub(b, a)), _len(_sub(c, d))) / t_reg)
                dv = min(1.0, max(_len(_sub(d, a)), _len(_sub(c, b))) / t_reg)
                self.face([grid[i][j], grid[i][k], grid[i + 1][k], grid[i + 1][j]],
                          [(0, 0), (du, 0), (du, dv), (0, dv)], reg)
        if cap and not closed_u:
            raise ValueError("an open sheet needs closed_u rows to be capped")
        if cap:
            for ring, verts in ((rows[0], grid[0]), (rows[-1], grid[-1])):
                self._cap(ring, verts, regions[0] if isinstance(region, (list, tuple)) else region, tile)
        return grid

    def _cap(self, ring, verts, region, tile):
        # Planar projection on the cap's dominant plane.
        cx = sum(p[0] for p in ring) / len(ring)
        cy = sum(p[1] for p in ring) / len(ring)
        cz = sum(p[2] for p in ring) / len(ring)
        spread = [max(abs(p[i] - c) for p in ring) for i, c in enumerate((cx, cy, cz))]
        drop = spread.index(min(spread))
        axes = [i for i in range(3) if i != drop]
        lo = [min(p[a] for p in ring) for a in axes]
        uvs = [((p[axes[0]] - lo[0]) / tile, (p[axes[1]] - lo[1]) / tile) for p in ring]
        self.face(list(reversed(verts)), list(reversed(uvs)), region)

    def sweep(self, stations, region, tile=None):
        """Closed profile rings (equal length) swept through stations and capped at both ends."""
        return self.sheet(stations, region, closed_u=True, cap=True, tile=tile)

    def box(self, center, size, region, yaw=0.0, tile=None, taper=1.0):
        """Oriented box split on tile multiples; yaw turns local +x toward -z (Bevy Y rotation)."""
        tile = tile or self.tile(region)
        sx, sy, sz = size
        cx, cy, cz = center
        ca, sa = cos(yaw), sin(yaw)
        xs, ys, zs = splits(sx, tile), splits(sy, tile), splits(sz, tile)

        def at(x, y, z):
            k = 1.0 + (taper - 1.0) * (y / sy)
            lx, lz = (x - sx / 2) * k, (z - sz / 2) * k
            return (cx + lx * ca + lz * sa, cy - sy / 2 + y, cz - lx * sa + lz * ca)

        cache = {}

        def v(x, y, z):
            key = (round(x, 6), round(y, 6), round(z, 6))
            if key not in cache:
                cache[key] = self.mesh.verts.new(self.to_blender(at(x, y, z)) + jitter)
            return cache[key]

        jitter = self._jitter()

        def grid(fixed, axis_u, axis_v, us, vs, flip):
            for i in range(len(us) - 1):
                for j in range(len(vs) - 1):
                    corners = []
                    for a, b in ((us[i], vs[j]), (us[i + 1], vs[j]), (us[i + 1], vs[j + 1]), (us[i], vs[j + 1])):
                        p = [0.0, 0.0, 0.0]
                        p[fixed[0]] = fixed[1]
                        p[axis_u], p[axis_v] = a, b
                        corners.append(v(*p))
                    du, dv = (us[i + 1] - us[i]) / tile, (vs[j + 1] - vs[j]) / tile
                    uvs = [(0, 0), (du, 0), (du, dv), (0, dv)]
                    if flip:
                        corners, uvs = corners[::-1], uvs[::-1]
                    self.face(corners, uvs, region)

        grid((2, sz), 0, 1, xs, ys, False)   # front (+z)
        grid((2, 0.0), 0, 1, xs, ys, True)   # back
        grid((0, sx), 2, 1, zs, ys, True)    # side +x
        grid((0, 0.0), 2, 1, zs, ys, False)  # side -x
        grid((1, sy), 0, 2, xs, zs, True)    # top
        grid((1, 0.0), 0, 2, xs, zs, False)  # bottom

    def prism(self, poly, origin, u_dir, n_dir, d0, d1, region, tile=None):
        """Extrude a 2D polygon (u along `u_dir`, v up) from depth d0 to d1 along `n_dir`.

        `tile` may be a number or a (u, v) pair; a banner passes its own size to fill
        the whole emblem region.
        """
        tile = tile or self.tile(region)
        tu, tv = tile if isinstance(tile, (list, tuple)) else (tile, tile)
        ox, oy, oz = origin

        def at(u, v, d):
            return (ox + u * u_dir[0] + d * n_dir[0], oy + v, oz + u * u_dir[1] + d * n_dir[1])

        jitter = self._jitter()
        fv = [self.mesh.verts.new(self.to_blender(at(u, v, d1)) + jitter) for u, v in poly]
        bv = [self.mesh.verts.new(self.to_blender(at(u, v, d0)) + jitter) for u, v in poly]
        umin, vmin = min(p[0] for p in poly), min(p[1] for p in poly)
        cap = [((u - umin) / tu, (v - vmin) / tv) for u, v in poly]
        self.face(fv, cap, region)
        self.face(list(reversed(bv)), list(reversed(cap)), region)
        depth = abs(d1 - d0) / tu
        for i in range(len(poly)):
            j = (i + 1) % len(poly)
            run = sqrt((poly[j][0] - poly[i][0]) ** 2 + (poly[j][1] - poly[i][1]) ** 2) / tv
            self.face([bv[i], bv[j], fv[j], fv[i]], [(0, 0), (run, 0), (run, depth), (0, depth)], region)

    def lathe(self, cx, cz, profile, region, sides=12, y0=0.0, squash=1.0, tile=None):
        """Surface of revolution: profile [(height, radius)] around a vertical axis, capped."""
        tile = tile or self.tile(region)
        # A zero radius would weld a whole ring into one point; tips keep a 6 mm cap instead.
        rows = [[(cx + max(r, 0.006) * cos(tau * k / sides), y0 + h, cz + max(r, 0.006) * sin(tau * k / sides) * squash)
                 for k in range(sides)] for h, r in profile]
        return self.sheet(rows, region, closed_u=True, cap=True, tile=tile)

    def tube(self, points, radii, region, sides=8, tile=None, squash=1.0, up=(0.0, 1.0, 0.0)):
        """Loft circles along a 3D path (bones, horns, ropes, limbs), capped at both ends."""
        rings = []
        n = len(points)
        for i, p in enumerate(points):
            a, b = points[max(0, i - 1)], points[min(n - 1, i + 1)]
            axis = _sub(b, a)
            ln = _len(axis) or 1.0
            axis = (axis[0] / ln, axis[1] / ln, axis[2] / ln)
            ref = up if abs(axis[0] * up[0] + axis[1] * up[1] + axis[2] * up[2]) < 0.9 else (1.0, 0.0, 0.0)
            e1 = _cross(axis, ref)
            e1 = _norm(e1)
            e2 = _cross(axis, e1)
            r = max(0.006, radii[i] if isinstance(radii, (list, tuple)) else radii)
            rings.append([(p[0] + r * (e1[0] * cos(tau * k / sides) + e2[0] * sin(tau * k / sides) * squash),
                           p[1] + r * (e1[1] * cos(tau * k / sides) + e2[1] * sin(tau * k / sides) * squash),
                           p[2] + r * (e1[2] * cos(tau * k / sides) + e2[2] * sin(tau * k / sides) * squash))
                          for k in range(sides)])
        return self.sheet(rings, region, closed_u=True, cap=True, tile=tile or max(0.5, self.tile(region)))

    def arch(self, center, u_dir, n_dir, radius, thickness, d0, d1, region, segments=8, rise=None):
        """Voussoir ring: a semicircular (or segmental) band of stones over an opening."""
        rise = radius if rise is None else rise
        outer, inner = [], []
        for i in range(segments + 1):
            a = pi * i / segments
            outer.append((cos(a) * (radius + thickness), sin(a) * (rise + thickness)))
            inner.append((cos(a) * radius, sin(a) * rise))
        for i in range(segments):
            poly = [inner[i], outer[i], outer[i + 1], inner[i + 1]]
            self.prism(poly, center, u_dir, n_dir, d0, d1, region)

    def pointed_arch(self, center, u_dir, n_dir, half, thickness, d0, d1, region, steps=4, sharp=1.2,
                     sides=(1, -1)):
        """Two-centred pointed arch over an opening `2 * half` wide; returns the extrados (left
        springing to apex) so spandrels can wrap it. `sharp` scales the arc radius against `half`;
        `sides=(1,)` builds only the left half for kits that mirror the other half."""
        radius = sharp * half
        c = radius - half

        def curve(r):
            # Left arc centred at (+c, 0) from the springing (-r + c, 0) up to the axis.
            top = acos(c / r)
            return [(c - r * cos(top * k / steps), r * sin(top * k / steps)) for k in range(steps + 1)]

        inner, outer = curve(radius), curve(radius + thickness)
        inner[-1], outer[-1] = (0.0, inner[-1][1]), (0.0, outer[-1][1])
        for side in sides:
            for k in range(steps):
                poly = [inner[k], outer[k], outer[k + 1], inner[k + 1]]
                if side < 0:
                    poly = [(-a, b) for a, b in reversed(poly)]
                self.prism(poly, center, u_dir, n_dir, d0, d1, region)
        return outer

    def finish(self):
        # BEAUTY never clips an ear across collinear section points, so long caps stay non-degenerate.
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="BEAUTY", ngon_method="BEAUTY")
        return self.mesh


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _norm(a):
    ln = _len(a) or 1.0
    return (a[0] / ln, a[1] / ln, a[2] / ln)
