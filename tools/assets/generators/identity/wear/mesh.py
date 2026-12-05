"""The wear module mesh: points, faces with part-local UVs, texture parts and rigid islands (ART-017).

A part is one rectangle of the module's atlas with one painter; its builders write UVs in [0, 1] of the
part and `atlas.pack` maps them into the atlas. A rigid island is a group of solids that shares one
anchor and one joint; cloth points belong to no island (-1).
"""

from dataclasses import dataclass, field

import numpy as np
from mathutils import Vector


@dataclass
class Part:
    name: str
    kind: str
    size: tuple          # texture domain in metres (across u, along v)
    dye: bool = False
    alpha: bool = False
    params: dict = field(default_factory=dict)
    rect: tuple = None   # (u0, v0, u1, v1) in the atlas, set by `atlas.pack`


@dataclass
class Island:
    joint: str = None    # None: the anchor vertex's dominant joint


class WearMesh:
    def __init__(self, lod):
        self.lod = lod
        self.points, self.vertex_island, self.vertex_part = [], [], []
        self.faces, self.face_uv, self.face_part = [], [], []
        self.parts, self.islands = [], []
        self._part_names = {}

    def part(self, name, kind, size, dye=False, alpha=False, **params):
        """The id of part `name`, created on first use."""
        if name not in self._part_names:
            self._part_names[name] = len(self.parts)
            self.parts.append(Part(name, kind, tuple(size), dye, alpha, params))
        return self._part_names[name]

    def island(self, joint=None):
        self.islands.append(Island(joint))
        return len(self.islands) - 1

    def point(self, xyz, part, island=-1):
        self.points.append(Vector(xyz))
        self.vertex_part.append(part)
        self.vertex_island.append(island)
        return len(self.points) - 1

    def face(self, ids, uv, part):
        self.faces.append(tuple(ids))
        self.face_uv.append([(float(u), float(v)) for u, v in uv])
        self.face_part.append(part)

    def triangles(self):
        return sum(len(face) - 2 for face in self.faces)

    def positions(self):
        return np.array([tuple(p) for p in self.points])

    # --- Topology helpers ----------------------------------------------------------------------------

    def grid(self, ids, part, us, vs, wrap, reverse=False):
        """Quads over a (rows, cols) id grid. `us` holds one local u per column (plus the closing column of
        a wrapped grid), `vs` one local v per row."""
        rows, cols = len(ids), len(ids[0])
        across = cols if wrap else cols - 1
        for r in range(rows - 1):
            for c in range(across):
                k = (c + 1) % cols
                quad = [ids[r][c], ids[r][k], ids[r + 1][k], ids[r + 1][c]]
                coords = [(us[c], vs[r]), (us[c + 1], vs[r]), (us[c + 1], vs[r + 1]), (us[c], vs[r + 1])]
                if reverse:
                    quad, coords = quad[::-1], coords[::-1]
                self.face(quad, coords, part)

    def fan(self, ring, centre_id, ring_uv, centre_uv, part, flip):
        """Close a ring around an existing centre point."""
        count = len(ring)
        for i in range(count):
            j = (i + 1) % count
            ids = [ring[i], ring[j], centre_id]
            coords = [ring_uv[i], ring_uv[j], centre_uv]
            if flip:
                ids, coords = ids[::-1], coords[::-1]
            self.face(ids, coords, part)

    def zip(self, outer, inner, outer_uv, inner_uv, part, flip):
        """Triangles between two closed loops of any counts, walked by their fractional positions."""
        a, b = len(outer), len(inner)
        i = j = 0
        while i < a or j < b:
            take_outer = j >= b or (i < a and (i + 1) / a <= (j + 1) / b)
            if take_outer:
                ids = [outer[i % a], outer[(i + 1) % a], inner[j % b]]
                coords = [outer_uv[i % a], outer_uv[(i + 1) % a], inner_uv[j % b]]
                i += 1
            else:
                ids = [outer[i % a], inner[(j + 1) % b], inner[j % b]]
                coords = [outer_uv[i % a], inner_uv[(j + 1) % b], inner_uv[j % b]]
                j += 1
            if flip:
                ids, coords = ids[::-1], coords[::-1]
            self.face(ids, coords, part)


def check_closed(points, faces):
    """Problems that would fail ART-003-I01 (welded closed two-manifold, consistent winding)."""
    weld = {}
    ids = [weld.setdefault(tuple(round(c, 5) for c in p), len(weld)) for p in points]
    edges = {}
    for face in faces:
        corners = [ids[i] for i in face]
        for k in range(len(corners)):
            start, end = corners[k], corners[(k + 1) % len(corners)]
            if start == end:
                return f"degenerate face {face}"
            edges[(start, end)] = edges.get((start, end), 0) + 1
    bad = [edge for edge, count in edges.items() if count != 1 or edges.get(edge[::-1]) != 1]
    return f"{len(bad)} open or doubled edges, e.g. {bad[:3]}" if bad else None
