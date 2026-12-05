"""A closed-shell mesh builder for hair and beard modules: points with skin, faces with UVs, tubes, slabs.

Every part a module adds is a closed solid (ART-003-I01): tubes are capped, slabs carry their own rim.
UVs address the module texture (`texture.py`): the left half holds alpha-clipped strand cards, the right
half opaque near-white hair for shells and tubes.
"""

from math import cos, sin, tau

import numpy as np
from mathutils import Vector

from .texture import SOLID_FROM_V

CARD_U = (0.0, 0.5)
SOLID_U = (0.5, 1.0)


class ModuleMesh:
    def __init__(self):
        self.points, self.skin, self.faces, self.uv = [], [], [], []

    def point(self, xyz, skin):
        self.points.append(Vector(xyz))
        self.skin.append([(skin, 1.0)] if isinstance(skin, str) else list(skin))
        return len(self.points) - 1

    def face(self, ids, uv):
        self.faces.append(list(ids))
        self.uv.append([tuple(map(float, coords)) for coords in uv])

    def triangles(self):
        return sum(len(face) - 2 for face in self.faces)

    def grid(self, rings, u_span, v_span=(0.0, 1.0), wrap=True, reverse=False, repeat=1):
        """Quads between consecutive rings; UVs run across (u) and along (v) inside the given spans.

        With `repeat`, u runs over its span about that many times across the rings (whole quads per period),
        so a shell round the whole head samples the texture at a strand's width instead of a lock's."""
        n = len(rings[0])
        across = n if wrap else n - 1
        u0, u1 = u_span
        v0, v1 = v_span
        period = min((p for p in range(1, across + 1) if across % p == 0), key=lambda p: abs(across / p - repeat))
        for j, (a, b) in enumerate(zip(rings, rings[1:])):
            for i in range(across):
                k = (i + 1) % n
                local = i % period
                us = (u0 + (u1 - u0) * local / period, u0 + (u1 - u0) * (local + 1) / period)
                vs = (v0 + (v1 - v0) * j / (len(rings) - 1), v0 + (v1 - v0) * (j + 1) / (len(rings) - 1))
                ids = [a[i], a[k], b[k], b[i]]
                coords = [(us[0], vs[0]), (us[1], vs[0]), (us[1], vs[1]), (us[0], vs[1])]
                if reverse:
                    ids, coords = ids[::-1], coords[::-1]
                self.face(ids, coords)

    def fan(self, ring, centre, skin, u_span, v, flip):
        """Close a ring with a fan around a new centre point (no concave n-gon caps)."""
        middle = self.point(centre, skin)
        u = (u_span[0] + u_span[1]) / 2
        n = len(ring)
        for i in range(n):
            a, b = ring[i], ring[(i + 1) % n]
            ids = [a, b, middle] if not flip else [b, a, middle]
            self.face(ids, [(u, v), (u, v), (u, v)])

    def tube(self, stations, sides, u_span=None, axis=(1.0, 0.0, 0.0), card=False, v_span=(SOLID_FROM_V, 0.9)):
        """Sweep elliptical sections (centre, width, depth, skin) and cap both ends with fans.

        A card tube maps the strand half of the texture with its roots (v = 1) at the first station."""
        rings = []
        count = len(stations)
        for j, (centre, width, depth, skin) in enumerate(stations):
            centre = Vector(centre)
            ahead = Vector(stations[min(j + 1, count - 1)][0]) - Vector(stations[max(j - 1, 0)][0])
            tangent = ahead.normalized() if ahead.length > 1e-9 else Vector((0, 0, -1))
            broad = Vector(axis) - tangent * tangent.dot(Vector(axis))
            if broad.length < 1e-6:
                broad = tangent.orthogonal()
            broad.normalize()
            normal = tangent.cross(broad).normalized()
            rings.append([self.point(centre + broad * (width * cos(tau * i / sides))
                                     + normal * (depth * sin(tau * i / sides)), skin) for i in range(sides)])
        span = CARD_U if card else (u_span or SOLID_U)
        v_span = (1.0, 0.02) if card else v_span
        self.grid(rings, span, v_span)
        first, last = stations[0], stations[-1]
        self.fan(rings[0], Vector(first[0]), first[3], span, v_span[0], True)
        self.fan(rings[-1], Vector(last[0]), last[3], span, v_span[1], False)
        return rings

    def slab(self, outer, inner, faces, rim, uv, skin):
        """A closed slab: `outer` and `inner` positions per source vertex over `faces`, joined at `rim` edges."""
        top = {i: self.point(outer[i], skin[i]) for i in uv}
        bottom = {i: self.point(inner[i], skin[i]) for i in uv}
        for face in faces:
            self.face([top[i] for i in face], [uv[i] for i in face])
            self.face([bottom[i] for i in face[::-1]], [uv[i] for i in face[::-1]])
        for a, b in rim:
            self.face([top[b], top[a], bottom[a], bottom[b]], [uv[b], uv[a], uv[a], uv[b]])

    def arrays(self):
        return np.array([tuple(p) for p in self.points]), self.faces, self.uv, self.skin
