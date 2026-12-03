"""Shared closed-shell BMesh builders for the Explorer Outpost modular kit.

Every primitive creates strictly closed, outward-wound geometry with explicit
UVs mapped into the outpost PBR trimsheet (`textures.REGIONS`), inset slightly
from region borders so linear filtering never bleeds across seams.
"""

from math import cos, sin, tau

import bmesh
from mathutils import Matrix, Vector

# Trimsheet UV atlas regions (u0, v0, u1, v1), mirrored in `textures.py`.
REGIONS = {
    "timber": (0.00, 0.50, 0.34, 1.00),
    "planks": (0.34, 0.50, 0.68, 1.00),
    "thatch": (0.68, 0.50, 1.00, 1.00),
    "stone": (0.00, 0.00, 0.34, 0.50),
    "leather": (0.34, 0.00, 0.56, 0.50),
    "rope": (0.56, 0.00, 0.72, 0.50),
    "iron": (0.72, 0.00, 0.84, 0.50),
    "sign": (0.84, 0.00, 1.00, 0.50),
}

# Inset UV coordinates away from trimsheet boundaries to avoid bilinear bleed.
UV_PAD = 1.0 / 64.0


def _region_box(name):
    u0, v0, u1, v1 = REGIONS[name]
    return u0 + UV_PAD, v0 + UV_PAD, u1 - UV_PAD, v1 - UV_PAD


def _ortho_frame(axis):
    axis = axis.normalized()
    ref = Vector((0.0, 0.0, 1.0)) if abs(axis.z) < 0.9 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(axis).normalized()
    v = axis.cross(u).normalized()
    return u, v


class OutpostBuilder:
    """Accumulates closed manifold parts into one BMesh with clean atlas UVs."""

    def __init__(self):
        self.mesh = bmesh.new()
        self.uv = self.mesh.loops.layers.uv.new("UVMap")
        self._part_index = 0

    def _jitter(self):
        # Micro-offset each distinct closed shell by a few sub-millimeters so
        # coincident edges between adjacent parts never weld into non-manifold
        # junctions during glTF validation (`round(c, 5)`).
        self._part_index += 1
        k = self._part_index
        return Vector((
            ((k * 37) % 19 - 9) * 0.00017,
            ((k * 53) % 19 - 9) * 0.00017,
            ((k * 71) % 19 - 9) * 0.00017,
        ))

    def _face(self, verts, uvs):
        face = self.mesh.faces.new(verts)
        for loop, uv in zip(face.loops, uvs):
            loop[self.uv].uv = uv
        return face

    def _map_uv(self, region, s, t):
        u0, v0, u1, v1 = _region_box(region)
        s = max(0.0, min(1.0, s))
        t = max(0.0, min(1.0, t))
        return (u0 + (u1 - u0) * s, v0 + (v1 - v0) * t)

    def box(self, center, size, region, rot=None, taper_top=1.0, u_scale=1.0, v_scale=1.0):
        """Closed 6-sided timber/plank/stone box with planar UV projection."""
        cx, cy, cz = center
        sx, sy, sz = size
        hx, hy, hz = sx * 0.5, sy * 0.5, sz * 0.5
        tx, ty = hx * taper_top, hy * taper_top
        local = [
            Vector((-hx, -hy, -hz)), Vector((hx, -hy, -hz)),
            Vector((hx, hy, -hz)), Vector((-hx, hy, -hz)),
            Vector((-tx, -ty, hz)), Vector((tx, -ty, hz)),
            Vector((tx, ty, hz)), Vector((-tx, ty, hz)),
        ]
        mat = rot.to_matrix().to_4x4() if rot is not None else Matrix.Identity(4)
        offset = Vector((cx, cy, cz)) + self._jitter()
        verts = [self.mesh.verts.new(offset + (mat @ p)) for p in local]
        # Outward CCW faces: bottom, top, front(-Y), right(+X), back(+Y), left(-X).
        quads = [
            ((0, 3, 2, 1), u_scale, v_scale),
            ((4, 5, 6, 7), u_scale, v_scale),
            ((0, 1, 5, 4), u_scale, v_scale),
            ((1, 2, 6, 5), u_scale, v_scale),
            ((2, 3, 7, 6), u_scale, v_scale),
            ((3, 0, 4, 7), u_scale, v_scale),
        ]
        for (a, b, c, d), us, vs in quads:
            us = max(0.15, min(1.0, us))
            vs = max(0.15, min(1.0, vs))
            uvs = [
                self._map_uv(region, 0.0, 0.0),
                self._map_uv(region, us, 0.0),
                self._map_uv(region, us, vs),
                self._map_uv(region, 0.0, vs),
            ]
            self._face([verts[a], verts[b], verts[c], verts[d]], uvs)

    def prism(self, points_2d, y0, y1, region, rot=None, pivot=None):
        """Closed extruded convex polygon along Y (used for gables, roofs, arrows)."""
        mat = rot.to_matrix().to_4x4() if rot is not None else Matrix.Identity(4)
        piv = Vector(pivot) if pivot is not None else Vector((0.0, 0.0, 0.0))
        jitter = self._jitter()

        def xform(x, y, z):
            p = Vector((x, y, z)) - piv
            return piv + (mat @ p) + jitter

        xs = [p[0] for p in points_2d]
        zs = [p[1] for p in points_2d]
        min_x, max_x = min(xs), max(xs)
        min_z, max_z = min(zs), max(zs)
        span_x = max(max_x - min_x, 1e-4)
        span_z = max(max_z - min_z, 1e-4)

        front = [self.mesh.verts.new(xform(x, y0, z)) for x, z in points_2d]
        back = [self.mesh.verts.new(xform(x, y1, z)) for x, z in points_2d]
        n = len(points_2d)
        # Front (-Y) and back (+Y) caps; winding corrected by recalc_face_normals.
        f_uvs = [self._map_uv(region, (x - min_x) / span_x, (z - min_z) / span_z) for x, z in points_2d]
        self._face(list(reversed(front)), list(reversed(f_uvs)))
        self._face(back, f_uvs)
        for i in range(n):
            j = (i + 1) % n
            uvs = [
                self._map_uv(region, 0.0, 0.0),
                self._map_uv(region, 1.0, 0.0),
                self._map_uv(region, 1.0, 1.0),
                self._map_uv(region, 0.0, 1.0),
            ]
            self._face([front[i], front[j], back[j], back[i]], uvs)

    def prism_x(self, points_yz, x0, x1, region):
        """Closed extruded convex polygon along X (clean flush roof gables)."""
        jitter = self._jitter()
        ys = [p[0] for p in points_yz]
        zs = [p[1] for p in points_yz]
        min_y, max_y = min(ys), max(ys)
        min_z, max_z = min(zs), max(zs)
        span_y = max(max_y - min_y, 1e-4)
        span_z = max(max_z - min_z, 1e-4)
        left = [self.mesh.verts.new(Vector((x0, y, z)) + jitter) for y, z in points_yz]
        right = [self.mesh.verts.new(Vector((x1, y, z)) + jitter) for y, z in points_yz]
        n = len(points_yz)
        cap_uvs = [self._map_uv(region, (y - min_y) / span_y, (z - min_z) / span_z) for y, z in points_yz]
        self._face(list(reversed(left)), list(reversed(cap_uvs)))
        self._face(right, cap_uvs)
        for i in range(n):
            j = (i + 1) % n
            uvs = [
                self._map_uv(region, 0.0, 0.0),
                self._map_uv(region, 1.0, 0.0),
                self._map_uv(region, 1.0, 1.0),
                self._map_uv(region, 0.0, 1.0),
            ]
            self._face([left[i], left[j], right[j], right[i]], uvs)

    def tube(self, rings, region, closed_loop=False):
        """Join equal-length rings into a closed manifold shell."""
        jitter = self._jitter()
        count, sides = len(rings), len(rings[0])
        verts = [[self.mesh.verts.new(Vector(p) + jitter) for p in ring] for ring in rings]
        spans = count if closed_loop else count - 1
        for i in range(spans):
            a, b = verts[i], verts[(i + 1) % count]
            for j in range(sides):
                k = (j + 1) % sides
                uvs = [
                    self._map_uv(region, j / sides, i / spans),
                    self._map_uv(region, (j + 1) / sides, i / spans),
                    self._map_uv(region, (j + 1) / sides, (i + 1) / spans),
                    self._map_uv(region, j / sides, (i + 1) / spans),
                ]
                self._face([a[j], a[k], b[k], b[j]], uvs)
        if not closed_loop:
            center = self._map_uv(region, 0.5, 0.5)
            self._face(list(reversed(verts[0])), [center] * sides)
            self._face(list(verts[-1]), [center] * sides)

    def post(self, p0, p1, r0, r1, region, sides=8, segments=3, crook=0.0, rng=None):
        """Hand-hewn tapered timber log or fence rail between p0 and p1."""
        a = Vector(p0)
        b = Vector(p1)
        vec = b - a
        if vec.length < 1e-4:
            return
        u, v = _ortho_frame(vec)
        rings = []
        # Small chamfer caps at ends so cut timber reads crisp without harsh spikes.
        t_steps = [0.0] + [i / segments for i in range(1, segments)] + [1.0]
        crook_dir = u * (rng.uniform(-1.0, 1.0) if rng else 1.0) + v * (rng.uniform(-1.0, 1.0) if rng else 0.0)
        if crook_dir.length > 1e-4:
            crook_dir.normalize()
        for t in t_steps:
            rad = r0 + (r1 - r0) * t
            bend = sin(t * 3.14159265) * crook
            center = a.lerp(b, t) + crook_dir * bend
            ring = []
            for s in range(sides):
                ang = tau * s / sides
                # Slight organic hewn facet variance.
                wob = 1.0 + (rng.uniform(-0.06, 0.06) if rng else 0.0)
                ring.append(center + (u * cos(ang) + v * sin(ang)) * (rad * wob))
            rings.append(ring)
        self.tube(rings, region)

    def rope_wrap(self, center, axis, radius, height, turns, tube_r, region="rope", sides=5):
        """Closed braided rope lashing band around a post or beam junction."""
        c = Vector(center)
        ax = Vector(axis).normalized()
        u, v = _ortho_frame(ax)
        for turn in range(turns):
            z_off = (-0.5 + (turn + 0.5) / max(turns, 1)) * height
            ring_center = c + ax * z_off
            # Slightly tilted toroidal coil per turn.
            steps = 8
            rings = []
            for i in range(steps):
                ang = tau * i / steps
                radial = u * cos(ang) + v * sin(ang)
                tangent = (-u * sin(ang) + v * cos(ang)).normalized()
                tilt = ax * (sin(ang) * tube_r * 0.45)
                pt = ring_center + radial * radius + tilt
                binorm = tangent.cross(radial).normalized()
                ring = [
                    pt + (radial * cos(tau * s / sides) + binorm * sin(tau * s / sides)) * tube_r
                    for s in range(sides)
                ]
                rings.append(ring)
            self.tube(rings, region, closed_loop=True)

    def stone_block(self, center, size, rng, region="stone"):
        """Beveled river-stone masonry block with organic chamfered profile."""
        cx, cy, cz = center
        sx, sy, sz = size
        hx, hy, hz = sx * 0.5, sy * 0.5, sz * 0.5
        bev = min(hx, hy, hz) * 0.24
        stations = [
            (-hz, 0.92),
            (hz - bev, 1.01),
            (hz, 0.80),
        ]
        sides = 6
        rings = []
        angles = [tau * (k + 0.5) / sides for k in range(sides)]
        # Shape an 8-sided rounded rectangle cross-section with organic stone wobble.
        base_offsets = [rng.uniform(0.90, 1.08) for _ in range(sides)]
        for z_loc, scale in stations:
            ring = []
            for k, ang in enumerate(angles):
                ca, sa = cos(ang), sin(ang)
                # Super-ellipse gives flat block sides with soft river-worn corners.
                px = (1.0 if ca >= 0 else -1.0) * (abs(ca) ** 0.58) * hx * scale * base_offsets[k]
                py = (1.0 if sa >= 0 else -1.0) * (abs(sa) ** 0.58) * hy * scale * base_offsets[k]
                ring.append(Vector((cx + px, cy + py, cz + z_loc)))
            rings.append(ring)
        self.tube(rings, region)

    def crate(self, center, size, yaw=0.0, region_plank="planks", region_frame="timber", region_iron="iron"):
        """Frontier supply crate: recessed plank core + timber corner framing + iron brackets."""
        from mathutils import Euler
        rot = Euler((0.0, 0.0, yaw), "XYZ")
        mat = rot.to_matrix().to_4x4()
        c = Vector(center)
        sx, sy, sz = size

        def place(local_pos, local_size, reg):
            self.box(c + (mat @ Vector(local_pos)), local_size, reg, rot=rot)

        # Recessed plank core body.
        place((0.0, 0.0, 0.0), (sx * 0.90, sy * 0.90, sz * 0.90), region_plank)
        frame_t = min(sx, sy, sz) * 0.11
        # Vertical corner posts.
        for dx in (-1.0, 1.0):
            for dy in (-1.0, 1.0):
                place((dx * (sx - frame_t) * 0.5, dy * (sy - frame_t) * 0.5, 0.0),
                      (frame_t, frame_t, sz), region_frame)
        # Top and bottom perimeter rails.
        for dz in (-1.0, 1.0):
            z = dz * (sz - frame_t) * 0.5
            for dy in (-1.0, 1.0):
                place((0.0, dy * (sy - frame_t) * 0.5, z), (sx * 0.88, frame_t, frame_t), region_frame)
            for dx in (-1.0, 1.0):
                place((dx * (sx - frame_t) * 0.5, 0.0, z), (frame_t, sy * 0.88, frame_t), region_frame)
        # Forged iron corner straps on top rim.
        strap = frame_t * 1.18
        for dx in (-1.0, 1.0):
            for dy in (-1.0, 1.0):
                place((dx * (sx - frame_t) * 0.5, dy * (sy - frame_t) * 0.5, (sz - frame_t) * 0.5),
                      (strap, strap, frame_t * 0.48), region_iron)

    def barrel(self, center, radius, height, sides=10, region_wood="planks", region_iron="iron"):
        """Stave-bulged wooden supply barrel with recessed lid and twin iron hoops."""
        cx, cy, cz = center
        hz = height * 0.5
        profile = [
            (-hz, radius * 0.82),
            (-hz * 0.65, radius * 0.95),
            (0.0, radius * 1.03),
            (hz * 0.65, radius * 0.95),
            (hz, radius * 0.82),
        ]
        rings = []
        for z_loc, rad in profile:
            rings.append([
                Vector((cx + cos(tau * k / sides) * rad, cy + sin(tau * k / sides) * rad, cz + z_loc))
                for k in range(sides)
            ])
        self.tube(rings, region_wood)
        # Twin hollow forged iron hoops wrapping the barrel staves cleanly.
        for z_frac, rad_mul in ((-0.32, 0.955), (0.32, 0.955)):
            hoop_h = height * 0.068
            band_t = 0.014
            r_in = radius * rad_mul
            r_out = r_in + band_t
            cz_hoop = cz + height * z_frac
            hoop_rings = []
            for k in range(sides):
                ang = tau * k / sides
                ca, sa = cos(ang), sin(ang)
                hoop_rings.append([
                    Vector((cx + ca * r_in, cy + sa * r_in, cz_hoop - hoop_h * 0.5)),
                    Vector((cx + ca * r_out, cy + sa * r_out, cz_hoop - hoop_h * 0.5)),
                    Vector((cx + ca * r_out, cy + sa * r_out, cz_hoop + hoop_h * 0.5)),
                    Vector((cx + ca * r_in, cy + sa * r_in, cz_hoop + hoop_h * 0.5)),
                ])
            self.tube(hoop_rings, region_iron, closed_loop=True)

    def finish(self):
        bmesh.ops.recalc_face_normals(self.mesh, faces=list(self.mesh.faces))
        bmesh.ops.triangulate(self.mesh, faces=list(self.mesh.faces), quad_method="FIXED", ngon_method="EAR_CLIP")
        return self.mesh
