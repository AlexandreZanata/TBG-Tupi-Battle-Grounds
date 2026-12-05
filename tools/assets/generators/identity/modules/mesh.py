"""A closed-shell mesh builder for hair and beard modules: points with skin and colour, faces with UVs and a
material, tubes, slabs.

Every part a module adds is a closed solid (ART-003-I01): tubes are capped, slabs carry their own rim.
Faces of material `HAIR` address the atlas (`texture.py`) through a region (`texture.CARD` for the
alpha-clipped strand cards, `texture.SOLID` for opaque hair) in region-local UVs; faces of material `FUR`
address the wrapping fur tile directly. A point's colour multiplies the texture (glTF COLOR_0): its alpha
thins the fur layers out.
"""

from math import cos, sin, tau

import numpy as np
from mathutils import Vector

from .texture import CARD, SOLID, SOLID_FROM_V, atlas

HAIR = 0
FUR = 1
WHITE = (1.0, 1.0, 1.0, 1.0)
# Tile units (a fur tile is a few centimetres) within which a UV snaps onto a tile line.
SNAP = 0.004


def seam_rounds(lengths, tile):
    """Whole tile repeats round each of a row of rings (`lengths` their perimeters, `tile` metres a repeat),
    neighbours differing by one at most. A ring's seam then lies on a tile line on both of its sides and no
    tile line falls strictly inside a seam edge, so cuts made from either side of the seam agree."""
    rounds = [max(1, int(round(length / tile))) for length in lengths]
    for order in (range(1, len(rounds)), range(len(rounds) - 2, -1, -1)):
        for j in order:
            neighbour = rounds[j - 1] if order.step == 1 else rounds[j + 1]
            rounds[j] = min(max(rounds[j], neighbour - 1), neighbour + 1)
    return rounds


class ModuleMesh:
    def __init__(self):
        self.points, self.skin, self.color, self.faces, self.uv, self.material = [], [], [], [], [], []
        self._cuts = {}

    def point(self, xyz, skin, color=WHITE):
        self.points.append(Vector(xyz))
        self.skin.append([(skin, 1.0)] if isinstance(skin, str) else list(skin))
        self.color.append(tuple(map(float, color)))
        return len(self.points) - 1

    def face(self, ids, uv, region=SOLID, material=HAIR):
        """A face with region-local UVs (atlas faces) or tile UVs, which may run past one tile (fur faces)."""
        if material == FUR:
            self._tiled(list(ids), [np.array(coords, dtype=float) for coords in uv])
            return
        self._add(ids, [atlas(region, *coords) for coords in uv], material)

    def _add(self, ids, uv, material):
        self.faces.append(list(ids))
        self.uv.append([tuple(map(float, coords)) for coords in uv])
        self.material.append(material)

    def _tiled(self, ids, uv):
        """Cut a fur face along whole-tile lines into pieces that each lie in one tile, and move each piece's
        UVs into [0, 1] (ART-003-I05); the fur tile wraps, so the cuts do not show. A cut point is shared by
        every face along the cut edge, so the surface stays closed."""
        # A corner a hair's breadth off a tile line moves onto it: a cut there would weld into its corner.
        # The same value always snaps the same way, so faces sharing the corner agree.
        uv = [np.where(np.abs(c - np.round(c)) < SNAP, np.round(c), c) for c in uv]
        pieces = [list(zip(ids, uv))]
        for axis in (0, 1):
            values = [c[axis] for c in uv]
            for line in range(int(np.floor(min(values))) + 1, int(np.ceil(max(values)))):
                pieces = [part for piece in pieces for part in self._split(piece, axis, line)]
        for piece in pieces:
            shift = np.floor(np.mean([c for _, c in piece], axis=0) + 1e-9)
            corners = [(i, np.clip(c - shift, 0.0, 1.0)) for i, c in piece]
            apex = self._apex(corners)
            corners = corners[apex:] + corners[:apex]
            for k in range(1, len(corners) - 1):
                trio = (corners[0], corners[k], corners[k + 1])
                self._add([i for i, _ in trio], [c for _, c in trio], FUR)

    def _split(self, piece, axis, line):
        """The parts of a convex `piece` [(point, uv)] on either side of the tile line uv[axis] = `line`."""
        # A corner within `SNAP` of the line counts as on it: a cut beside it (where an earlier cut along the
        # other axis left a point next to a tile corner) would weld into a zero-area triangle.
        sides = ([], [])
        for (i, a), (j, b) in zip(piece, piece[1:] + piece[:1]):
            offset = a[axis] - line
            if offset <= SNAP:
                sides[0].append((i, a))
            if offset >= -SNAP:
                sides[1].append((i, a))
            if (offset < -SNAP and b[axis] - line > SNAP) or (offset > SNAP and b[axis] - line < -SNAP):
                cut = self._cut(i, j, a, b, axis, line)
                sides[0].append(cut)
                sides[1].append(cut)
        return [side for side in sides if len(side) >= 3]

    def _cut(self, i, j, a, b, axis, line):
        """The point where edge i-j crosses a tile line, made once per edge and line; its UV is this face's
        (faces either side of a tube's seam give the same point different UVs)."""
        if i > j:
            i, j, a, b = j, i, b, a
        t = (line - a[axis]) / (b[axis] - a[axis])
        key = (i, j, axis, line)
        if key not in self._cuts:
            weights = {}
            for share, influences in ((1 - t, self.skin[i]), (t, self.skin[j])):
                for name, weight in influences:
                    weights[name] = weights.get(name, 0.0) + share * weight
            color = tuple((1 - t) * x + t * y for x, y in zip(self.color[i], self.color[j]))
            self._cuts[key] = self.point(self.points[i].lerp(self.points[j], t), list(weights.items()), color)
        uv = a + (b - a) * t
        uv[axis] = line
        return self._cuts[key], uv

    @staticmethod
    def _apex(corners):
        """The corner to fan a convex piece from whose triangles are least thin (cut points can line up)."""
        def worst(start):
            ring = corners[start:] + corners[:start]
            areas = []
            for k in range(1, len(ring) - 1):
                (ax, ay), (bx, by) = ring[k][1] - ring[0][1], ring[k + 1][1] - ring[0][1]
                areas.append(abs(float(ax * by - ay * bx)))
            return min(areas)
        return max(range(len(corners)), key=worst)

    def triangles(self):
        return sum(len(face) - 2 for face in self.faces)

    def grid(self, rings, u_span, v_span=(0.0, 1.0), wrap=True, reverse=False, repeat=1, region=SOLID, v_rows=None):
        """Quads between consecutive rings; UVs run across (u) and along (v) inside the given spans, or along
        `v_rows` (one v per ring).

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
                if v_rows is not None:
                    vs = (v_rows[j], v_rows[j + 1])
                else:
                    vs = (v0 + (v1 - v0) * j / (len(rings) - 1), v0 + (v1 - v0) * (j + 1) / (len(rings) - 1))
                ids = [a[i], a[k], b[k], b[i]]
                coords = [(us[0], vs[0]), (us[1], vs[0]), (us[1], vs[1]), (us[0], vs[1])]
                if reverse:
                    ids, coords = ids[::-1], coords[::-1]
                self.face(ids, coords, region)

    def fan(self, ring, centre, skin, u_span, v, flip, region=SOLID, color=WHITE):
        """Close a ring with a fan around a new centre point (no concave n-gon caps)."""
        middle = self.point(centre, skin, color)
        u = (u_span[0] + u_span[1]) / 2
        n = len(ring)
        for i in range(n):
            a, b = ring[i], ring[(i + 1) % n]
            ids = [a, b, middle] if not flip else [b, a, middle]
            self.face(ids, [(u, v), (u, v), (u, v)], region)

    def _rings(self, stations, sides, axis, color):
        """Elliptical sections (centre, width, depth, skin) swept along the stations."""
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
                                     + normal * (depth * sin(tau * i / sides)), skin, color) for i in range(sides)])
        return rings

    def fur_tube(self, stations, sides, tile, color, axis=(1.0, 0.0, 0.0)):
        """A closed tube like `tube` in fur faces, its hairs running down it from the first station: UVs in
        repeats of the fur tile round each section and along the stations, `tile` (across, along) metres a
        repeat, so a tile stretched along a long lock draws its hairs that much longer."""
        across, lengthwise = tile
        rings = self._rings(stations, sides, axis, color)
        centres = [Vector(station[0]) for station in stations]
        along = np.concatenate(([0.0], np.cumsum([(b - a).length for a, b in zip(centres, centres[1:])])))
        v = (along[-1] - along) / lengthwise
        # The same whole number of repeats round every section, one that divides `sides`: tile lines then
        # meet each end only at its ring's points, so the end fans (whose centre UV differs per face) are
        # never cut, and both faces of a spoke agree.
        perimeter = np.median([np.pi * (1.5 * (w + d) - np.sqrt(w * d)) for _, w, d, _ in stations])
        rounds = min((d for d in range(1, sides + 1) if sides % d == 0), key=lambda d: abs(d - perimeter / across))

        def uv(j, i):
            return (rounds * i / sides, v[j])

        for j in range(len(rings) - 1):
            for i in range(sides):
                k = (i + 1) % sides
                ids = [rings[j][i], rings[j][k], rings[j + 1][k], rings[j + 1][i]]
                self.face(ids, [uv(j, i), uv(j, i + 1), uv(j + 1, i + 1), uv(j + 1, i)], material=FUR)
        for j, flip in ((0, True), (len(rings) - 1, False)):
            middle = self.point(centres[j], stations[j][3], color)
            for i in range(sides):
                ids = [rings[j][i], rings[j][(i + 1) % sides], middle]
                coords = [uv(j, i), uv(j, i + 1), (rounds * (i + 0.5) / sides, v[j])]
                if flip:
                    ids, coords = [ids[1], ids[0], ids[2]], [coords[1], coords[0], coords[2]]
                self.face(ids, coords, material=FUR)

    def tube(self, stations, sides, u_span=(0.0, 1.0), axis=(1.0, 0.0, 0.0), card=False, v_span=(SOLID_FROM_V, 0.9),
             color=WHITE):
        """Sweep elliptical sections (centre, width, depth, skin) and cap both ends with fans.

        A card tube maps the strand cards with their roots (v = 1) at the first station."""
        rings = self._rings(stations, sides, axis, color)
        region = CARD if card else SOLID
        v_span = (1.0, 0.02) if card else v_span
        self.grid(rings, u_span, v_span, region=region)
        first, last = stations[0], stations[-1]
        self.fan(rings[0], Vector(first[0]), first[3], u_span, v_span[0], True, region, color)
        self.fan(rings[-1], Vector(last[0]), last[3], u_span, v_span[1], False, region, color)
        return rings

    def slab(self, outer, inner, faces, rim, uv, skin, color=None, region=SOLID, material=HAIR):
        """A closed slab: `outer` and `inner` positions per source vertex over `faces`, joined at `rim` edges."""
        color = color or {}
        top = {i: self.point(outer[i], skin[i], color.get(i, WHITE)) for i in uv}
        bottom = {i: self.point(inner[i], skin[i], color.get(i, WHITE)) for i in uv}
        for face in faces:
            self.face([top[i] for i in face], [uv[i] for i in face], region, material)
            self.face([bottom[i] for i in face[::-1]], [uv[i] for i in face[::-1]], region, material)
        for a, b in rim:
            self.face([top[b], top[a], bottom[a], bottom[b]], [uv[b], uv[a], uv[a], uv[b]], region, material)

    def absorb(self, other):
        """Append another module mesh's points and faces."""
        offset = len(self.points)
        self.points += other.points
        self.skin += other.skin
        self.color += other.color
        self.faces += [[i + offset for i in face] for face in other.faces]
        self.uv += other.uv
        self.material += other.material

    def arrays(self):
        return np.array([tuple(p) for p in self.points]), self.faces, self.uv, self.skin
