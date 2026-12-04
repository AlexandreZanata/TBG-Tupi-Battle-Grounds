"""Closed two-manifold plant parts: tapered tubes and lens leaf cards carrying UV and wind layers.

Every part is a sealed, outward-wound shell (ART-003-I01) so the validator's welded-edge
check passes on single-sided materials (ART-009-I03). Each loop carries two UV layers:
`UVMap` (texture, always inside [0, 1]) and `wind` (U bend weight, V flutter weight; ENV03).
"""

from math import cos, sin, tau

import bmesh
import bpy
from mathutils import Matrix, Vector

UP = Vector((0.0, 0.0, 1.0))
MIN_HALF_WIDTH_M = 0.0025


def _clamp01(value):
    return 0.0 if value < 0.0 else 1.0 if value > 1.0 else value


def _perpendicular(axis):
    ref = UP if abs(axis.z) < 0.92 else Vector((1.0, 0.0, 0.0))
    return ref.cross(axis).normalized()


class PlantMesh:
    """Accumulates closed shells for one primitive (one material) of a plant."""

    def __init__(self):
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")
        self.wind = self.bm.loops.layers.uv.new("wind")
        self.normals = []
        self.serial = 0

    @property
    def triangles(self):
        return len(self.bm.faces)

    def jitter(self, scale=1.0):
        """Deterministic sub-millimetre offset so separate shells never weld together."""
        self.serial += 1
        k = self.serial
        return Vector((((k * 37) % 23 - 11) * 0.00009, ((k * 53) % 23 - 11) * 0.00009,
                       ((k * 71) % 23 - 11) * 0.00009)) * scale

    def vert(self, co):
        return self.bm.verts.new(co)

    def tri(self, verts, uvs, winds, normals=None):
        face = self.bm.faces.new(verts)
        for loop, uv, wind in zip(face.loops, uvs, winds):
            loop[self.uv].uv = (_clamp01(uv[0]), _clamp01(uv[1]))
            # The glTF exporter stores V as 1 - v: author 1 - flutter so TEXCOORD_1.y == flutter
            # (same convention as forest_kit/vegetation.py; the foliage shader reads it as is).
            loop[self.wind].uv = (_clamp01(wind[0]), 1.0 - _clamp01(wind[1]))
        self.normals.extend(normals if normals else (None, None, None))

    # Tubes --------------------------------------------------------------------------------
    def tube(self, points, radii, bends, sides, uv_box=(0.0, 0.0, 1.0, 1.0), tile_len=None,
             segments=None, apex=False, cap=True, profile=None, flutter=0.0, twist=0.0):
        """Sweep a closed tapered tube along `points` (dense polyline, base first).

        The path is resampled uniformly by arc length into `segments` bands. With `tile_len`
        the texture repeats an integer number of times along the tube: rings land exactly on
        repeat boundaries so every UV stays inside `uv_box`. `apex` closes the tip in a point,
        `cap` seals the base with a fan. `profile(t, angle)` scales the ring radius
        (flutes, buttresses, flattening).
        """
        pts = [Vector(p) for p in points]
        lengths = [0.0]
        for a, b in zip(pts, pts[1:]):
            lengths.append(lengths[-1] + (b - a).length)
        total = lengths[-1]
        if total < 1e-4:
            return
        segs = segments or max(1, len(pts) - 1)
        repeats = max(1, round(total / tile_len)) if tile_len else 1
        per_tile = max(1, round(segs / repeats))
        segs = per_tile * repeats
        samples = [self._sample(pts, lengths, radii, bends, total * i / segs) for i in range(segs + 1)]
        # Each ring carries (v of the band below, v of the band above); repeat boundaries reset to 0.
        vpairs = []
        for i in range(segs + 1):
            local = i % per_tile
            below = 1.0 if (local == 0 and i > 0) else local / per_tile
            vpairs.append((below, local / per_tile))
        self.sweep([q[0] for q in samples], [q[1] for q in samples], [q[2] for q in samples], vpairs, sides,
                   uv_box, apex=apex, cap=cap, profile=profile, flutter=flutter, twist=twist)

    def sweep(self, centres, radii, bends, vpairs, sides, uv_box=(0.0, 0.0, 1.0, 1.0), apex=False, cap=True,
              profile=None, flutter=0.0, twist=0.0):
        """Rings exactly at `centres`; `vpairs[i]` = (V of the band below ring i, V of the band above)."""
        count = len(centres)
        jit = self.jitter()
        frames = self._frames(centres)
        u0, v0, u1, v1 = uv_box
        rings = []
        last = count - 1 if apex else count
        for i in range(last):
            tangent, normal, binormal = frames[i]
            t = i / (count - 1)
            ring = []
            for k in range(sides):
                angle = tau * k / sides + twist * t
                scale = profile(t, angle) if profile else 1.0
                offset = (normal * cos(angle) + binormal * sin(angle)) * max(radii[i] * scale, 0.0006)
                ring.append(self.vert(centres[i] + offset + jit))
            rings.append(ring)
        tip = self.vert(centres[-1] + jit) if apex else None

        def wind(i):
            return (bends[i], flutter)

        def vv(value):
            return v0 + (v1 - v0) * value

        for i in range(count - 1):
            va, vb = vv(vpairs[i][1]), vv(vpairs[i + 1][0])
            if apex and i == count - 2:
                for k in range(sides):
                    kn = (k + 1) % sides
                    ua = u0 + (u1 - u0) * k / sides
                    ub = u0 + (u1 - u0) * (k + 1) / sides
                    self.tri((rings[i][k], rings[i][kn], tip), ((ua, va), (ub, va), ((ua + ub) * 0.5, vb)),
                             (wind(i), wind(i), wind(i + 1)))
                continue
            lower, upper = rings[i], rings[i + 1]
            for k in range(sides):
                kn = (k + 1) % sides
                ua = u0 + (u1 - u0) * k / sides
                ub = u0 + (u1 - u0) * (k + 1) / sides
                self.tri((lower[k], lower[kn], upper[kn]), ((ua, va), (ub, va), (ub, vb)),
                         (wind(i), wind(i), wind(i + 1)))
                self.tri((lower[k], upper[kn], upper[k]), ((ua, va), (ub, vb), (ua, vb)),
                         (wind(i), wind(i + 1), wind(i + 1)))
        uc = (u0 + u1) * 0.5
        if cap:
            centre = self.vert(centres[0] - frames[0][0] * min(radii[0] * 0.3, 0.01) + jit)
            for k in range(sides):
                kn = (k + 1) % sides
                self.tri((centre, rings[0][kn], rings[0][k]), ((uc, v0), (uc, v0), (uc, v0)),
                         (wind(0), wind(0), wind(0)))
        if not apex:
            end = len(rings) - 1
            centre = self.vert(centres[-1] + frames[-1][0] * min(radii[-1] * 0.3, 0.01) + jit)
            for k in range(sides):
                kn = (k + 1) % sides
                self.tri((rings[end][k], rings[end][kn], centre), ((uc, v1), (uc, v1), (uc, v1)),
                         (wind(end), wind(end), wind(end)))

    @staticmethod
    def _sample(pts, lengths, radii, bends, at):
        for i in range(len(lengths) - 1):
            if at <= lengths[i + 1] or i == len(lengths) - 2:
                span = max(lengths[i + 1] - lengths[i], 1e-9)
                f = min(max((at - lengths[i]) / span, 0.0), 1.0)
                return (pts[i].lerp(pts[i + 1], f), radii[i] + (radii[i + 1] - radii[i]) * f,
                        bends[i] + (bends[i + 1] - bends[i]) * f)
        return pts[-1], radii[-1], bends[-1]

    @staticmethod
    def _frames(centres):
        """Parallel-transport frames so rings never twist along curved stems."""
        count = len(centres)
        tangents = []
        for i in range(count):
            a = centres[max(i - 1, 0)]
            b = centres[min(i + 1, count - 1)]
            d = b - a
            tangents.append(d.normalized() if d.length > 1e-9 else UP.copy())
        normal = _perpendicular(tangents[0])
        frames = []
        for tangent in tangents:
            normal = normal - tangent * normal.dot(tangent)
            normal = normal.normalized() if normal.length > 1e-6 else _perpendicular(tangent)
            frames.append((tangent, normal, tangent.cross(normal).normalized()))
        return frames

    # Lens leaf cards ----------------------------------------------------------------------
    def card(self, origin, direction, side, length, half_width, tile, bend=(0.5, 1.0),
             flutter=(0.0, 1.0), droop=0.0, cup=0.0, twist=0.0, thick=0.003, outward=None,
             soft=0.35, rows=2, face=None):
        """Add a curved, closed leaf card mapped onto one atlas tile.

        `tile` supplies the UV box and the alpha envelope per row so the card hugs the
        painted silhouette (less overdraw, tapered tips). The spine droops by `droop`
        radians toward the ground, `cup` lifts the edges, `twist` rolls the blade.
        Perimeter vertices are shared by both faces; the midrib splits into a thin ridge,
        so the shell is closed with positive volume. Custom normals blend the blade
        normal with `outward` (crown-relative) for soft, volumetric canopy shading.
        """
        rows = max(1, rows)
        envelope = tile.envelope(rows)
        direction = Vector(direction).normalized()
        side = Vector(side)
        side = (side - direction * side.dot(direction))
        side = side.normalized() if side.length > 1e-6 else _perpendicular(direction)
        if face is not None and side.cross(direction).dot(Vector(face)) < 0.0:
            side = -side
        jit = self.jitter()
        spine, frames = self._spine(Vector(origin) + jit, direction, side, length, rows, droop, twist)
        u0, v0, u1, v1 = tile.box
        uc, hu = (u0 + u1) * 0.5, (u1 - u0) * 0.5
        left, mid_top, mid_bottom, right, uvs, winds, ups = [], [], [], [], [], [], []
        for j in range(rows + 1):
            t = j / rows
            d, s, n = frames[j]
            w = max(half_width * envelope[j], MIN_HALF_WIDTH_M)
            lift = n * (cup * half_width * envelope[j] ** 2)
            centre = spine[j]
            left.append(self.vert(centre - s * w + lift))
            right.append(self.vert(centre + s * w + lift))
            if rows == 1:
                pass
            elif 0 < j < rows:
                mid_top.append(self.vert(centre + n * thick))
                mid_bottom.append(self.vert(centre - n * thick))
            else:
                shared = self.vert(centre)
                mid_top.append(shared)
                mid_bottom.append(shared)
            v = v0 + (v1 - v0) * t
            uvs.append(((uc - hu * envelope[j], v), (uc, v), (uc + hu * envelope[j], v)))
            b = bend[0] + (bend[1] - bend[0]) * t
            f = flutter[0] + (flutter[1] - flutter[0]) * t ** 1.3
            winds.append(((b, min(1.0, f + 0.12 * t)), (b, f), (b, min(1.0, f + 0.12 * t))))
            ups.append(n)
        if rows == 1:
            self._pyramid(left, right, mid_top, spine, frames, uvs, winds, thick, outward, soft)
            return
        for j in range(rows):
            a, b = j, j + 1
            # Every triangle must touch an interior midrib vertex, otherwise its top and bottom
            # copies coincide: pivot the diagonals on the interior end of the band.
            left_pivot, right_pivot = (1, 0) if a > 0 else (2, 3)
            for mids, top in ((mid_top, True), (mid_bottom, False)):
                self._quad_pair((left[a], mids[a], mids[b], left[b]), ((a, 0), (a, 1), (b, 1), (b, 0)), left_pivot,
                                uvs, winds, ups, outward, soft, top)
                self._quad_pair((mids[a], right[a], right[b], mids[b]), ((a, 1), (a, 2), (b, 2), (b, 1)), right_pivot,
                                uvs, winds, ups, outward, soft, top)

    def _normal(self, vertex, up, outward, soft, top):
        base = up if top else -up
        if outward is None or soft <= 0.0:
            return base.copy()
        radial = vertex.co - Vector(outward)
        radial = radial.normalized() if radial.length > 1e-6 else base
        blended = base * (1.0 - soft) + radial * soft
        return blended.normalized() if blended.length > 1e-6 else base.copy()

    def _quad_pair(self, verts, keys, pivot, uvs, winds, ups, outward, soft, top):
        """Split a quad (counter-clockwise seen from the top) along the diagonal through `pivot`."""
        k = pivot
        for tri in ((k, k + 1, k + 2), (k, k + 2, k + 3)):
            idx = [i % 4 for i in tri] if top else [tri[0] % 4, tri[2] % 4, tri[1] % 4]
            vs = [verts[i] for i in idx]
            ks = [keys[i] for i in idx]
            normals = [self._normal(v, ups[key[0]], outward, soft, top) for v, key in zip(vs, ks)]
            self.tri(vs, [uvs[r][c] for r, c in ks], [winds[r][c] for r, c in ks], normals)

    def _pyramid(self, left, right, mids, spine, frames, uvs, winds, thick, outward, soft):
        """Single-row card: four corners around a raised centre on each face (8 triangles)."""
        d, s, n = frames[0]
        centre = (spine[0] + spine[1]) * 0.5
        u_mid = (uvs[0][1][0], (uvs[0][1][1] + uvs[1][1][1]) * 0.5)
        w_mid = tuple((winds[0][1][i] + winds[1][1][i]) * 0.5 for i in range(2))
        ring = [(left[0], uvs[0][0], winds[0][0]), (right[0], uvs[0][2], winds[0][2]),
                (right[1], uvs[1][2], winds[1][2]), (left[1], uvs[1][0], winds[1][0])]
        for sign, top in ((1.0, True), (-1.0, False)):
            apex = self.vert(centre + n * thick * sign)
            for k in range(4):
                p, q = ring[k], ring[(k + 1) % 4]
                verts = (p[0], q[0], apex) if top else (q[0], p[0], apex)
                uv = (p[1], q[1], u_mid) if top else (q[1], p[1], u_mid)
                wd = (p[2], q[2], w_mid) if top else (q[2], p[2], w_mid)
                normals = [self._normal(v, n, outward, soft, top) for v in verts]
                self.tri(verts, uv, wd, normals)

    @staticmethod
    def _spine(origin, direction, side, length, rows, droop, twist):
        """Spine points and (forward, side, up) frames; the blade bends toward the ground."""
        step = length / rows
        points, frames = [origin], []
        d = direction.copy()
        s = side.copy()
        axis = d.cross(-UP)
        axis = axis.normalized() if axis.length > 1e-4 else s.copy()
        for j in range(rows + 1):
            n = s.cross(d).normalized()
            if twist:
                rot = Matrix.Rotation(twist * j / rows, 3, d)
                s_t = (rot @ s).normalized()
                n = s_t.cross(d).normalized()
                frames.append((d.copy(), s_t, n))
            else:
                frames.append((d.copy(), s.copy(), n))
            if j < rows:
                points.append(points[-1] + d * step)
                rot = Matrix.Rotation(droop / rows, 3, axis)
                d = (rot @ d).normalized()
                s = (rot @ s)
                s = (s - d * s.dot(d)).normalized()
        return points, frames

    # Output -------------------------------------------------------------------------------
    def to_object(self, name, material, parent):
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        mesh.uv_layers.active = mesh.uv_layers["UVMap"]
        mesh.uv_layers["UVMap"].active_render = True
        for polygon in mesh.polygons:
            polygon.use_smooth = True
        if any(n is not None for n in self.normals):
            zero = Vector((0.0, 0.0, 0.0))
            mesh.normals_split_custom_set([n if n is not None else zero for n in self.normals])
        mesh.materials.append(material)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        obj.parent = parent
        return obj
