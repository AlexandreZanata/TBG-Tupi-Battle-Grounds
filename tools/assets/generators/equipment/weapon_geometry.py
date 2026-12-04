"""Closed-shell geometry for articulated ranged weapons (ART-003-I01, ART-015).

Authoring space is Blender's: +Z up, muzzle (front) toward -Y, weapon-left
toward +X. A `Part` is one closed shell bound to one joint (or blended by a
weight function). Its faces carry island-local UVs in meters, so the texture
packer can give every island the same physical texel density and paint wood
grain along each part's own long axis (ART-009).
"""

import zlib
from dataclasses import dataclass, field
from math import cos, sin, tau

from mathutils import Matrix, Vector

X = Vector((1.0, 0.0, 0.0))
Y = Vector((0.0, 1.0, 0.0))
Z = Vector((0.0, 0.0, 1.0))
FRONT = Vector((0.0, -1.0, 0.0))


@dataclass
class Island:
    """One rectangle of the texture atlas, `width` x `height` meters before packing."""

    material: str
    width: float
    height: float
    kind: str = "plane"
    params: dict = field(default_factory=dict)
    importance: float = 1.0


@dataclass
class Part:
    """One closed shell: vertices, per-vertex joint weights and faces with island UVs."""

    name: str
    joint: str = "weapon_root"
    sharp_deg: float = 48.0
    importance: float = 1.0
    verts: list = field(default_factory=list)
    weights: list = field(default_factory=list)
    faces: list = field(default_factory=list)
    islands: list = field(default_factory=list)

    def vert(self, co):
        self.verts.append(Vector(co))
        self.weights.append({self.joint: 1.0})
        return len(self.verts) - 1

    def island(self, material, width, height, kind="plane", params=None):
        self.islands.append(Island(material, max(width, 1e-4), max(height, 1e-4), kind, dict(params or {}),
                                   self.importance))
        return len(self.islands) - 1

    def reweight(self, weight_fn):
        """Replace rigid weights with `weight_fn(co) -> {joint: weight}` (normalized here)."""
        for index, co in enumerate(self.verts):
            raw = {name: w for name, w in weight_fn(co).items() if w > 1e-4}
            total = sum(raw.values())
            self.weights[index] = {name: w / total for name, w in raw.items()}


# ---------------------------------------------------------------- frames and rings

def frame(tangent, up_hint=Z):
    """(side, up) perpendicular to `tangent`, with `up` as close to `up_hint` as possible."""
    t = tangent.normalized()
    hint = up_hint if abs(t.dot(up_hint.normalized())) < 0.98 else (X if abs(t.dot(X)) < 0.9 else Y)
    side = hint.cross(t).normalized()
    up = t.cross(side).normalized()
    return side, up


def ring_ellipse(center, side, up, half_w, half_h, count=12, power=2.0, start=-0.25):
    """Superellipse ring; `power` > 2 squares it off. Starts at `start` turns (-0.25 = bottom)."""
    points = []
    for k in range(count):
        angle = tau * (start + k / count)
        c, s = cos(angle), sin(angle)
        ex = 2.0 / power
        x = (abs(c) ** ex) * (1 if c >= 0 else -1) * half_w
        y = (abs(s) ** ex) * (1 if s >= 0 else -1) * half_h
        points.append(center + side * x + up * y)
    return points


def rounded_rect(half_w, top, bottom, radius, corner_segments=2, top_w=None):
    """2D outline of a rounded rectangle from y=-bottom to y=top, starting at the bottom center.

    `top_w` narrows the upper corners (a stock's comb or a barrel channel).
    Returns (outline, corner_fractions) so the painter can wear the edges.
    """
    top_w = half_w if top_w is None else top_w
    radius = min(radius, half_w * 0.9, top_w * 0.9, (top + bottom) * 0.45)
    corners = (((half_w - radius), -(bottom - radius), -0.25),
               ((top_w - radius), (top - radius), 0.0),
               (-(top_w - radius), (top - radius), 0.25),
               (-(half_w - radius), -(bottom - radius), 0.5))
    outline = [(0.0, -bottom)]
    for cx, cy, turn in corners:
        for step in range(corner_segments + 1):
            angle = tau * (turn + 0.25 * step / corner_segments)
            outline.append((cx + radius * cos(angle), cy + radius * sin(angle)))
        if turn == 0.0:
            outline.append((0.0, top))
    perimeter = [0.0]
    for a, b in zip(outline, outline[1:] + outline[:1]):
        perimeter.append(perimeter[-1] + ((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) ** 0.5)
    total = perimeter[-1]
    fractions = []
    base = 1
    for _ in corners:
        middle = base + corner_segments // 2
        fractions.append(perimeter[middle] / total)
        base += corner_segments + 1
        if base == corner_segments * 2 + 3:
            base += 1
    return outline, fractions


def offset_outline(outline, distance):
    """Miter offset of a closed CCW 2D outline (negative = inset)."""
    count = len(outline)
    out = []
    for i in range(count):
        p0, p1, p2 = Vector(outline[i - 1]), Vector(outline[i]), Vector(outline[(i + 1) % count])
        d0 = (p1 - p0).normalized()
        d1 = (p2 - p1).normalized()
        n0 = Vector((d0.y, -d0.x))
        n1 = Vector((d1.y, -d1.x))
        bisector = n0 + n1
        if bisector.length < 1e-6:
            bisector = n1
        bisector.normalize()
        scale = 1.0 / max(bisector.dot(n1), 0.35)
        q = p1 + bisector * distance * scale
        out.append((q.x, q.y))
    return out


def outline_area(outline):
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))


def ccw(outline):
    return outline if outline_area(outline) > 0 else list(reversed(outline))


# ---------------------------------------------------------------- lofts

def _newell(points):
    normal = Vector()
    for a, b in zip(points, points[1:] + points[:1]):
        normal.x += (a.y - b.y) * (a.z + b.z)
        normal.y += (a.z - b.z) * (a.x + b.x)
        normal.z += (a.x - b.x) * (a.y + b.y)
    return normal.normalized() if normal.length > 1e-12 else Z.copy()


def _cap(part, indices, material, basis, params):
    points = [part.verts[i] for i in indices]
    center = sum(points, Vector()) / len(points)
    if basis is None:
        normal = _newell(points)
        v_axis = Z - normal * Z.dot(normal)
        if v_axis.length < 0.2:
            v_axis = FRONT - normal * FRONT.dot(normal)
        v_axis.normalize()
        u_axis = v_axis.cross(normal).normalized()
    else:
        u_axis, v_axis = basis
    coords = [((p - center).dot(u_axis), (p - center).dot(v_axis)) for p in points]
    low_u, low_v = min(c[0] for c in coords), min(c[1] for c in coords)
    width = max(c[0] for c in coords) - low_u
    height = max(c[1] for c in coords) - low_v
    outline = [(c[0] - low_u, c[1] - low_v) for c in coords]
    island = part.island(material, width, height, "plane", {**params, "outline": outline})
    part.faces.append((tuple(indices), island, tuple(outline)))


def loft(part, rings, material, *, caps=(True, True), closed=False, segments=None, params=None,
         cap_material=None, cap_basis=(None, None), cap_params=None, edges_u=()):
    """Join equal-length rings into one closed shell.

    `segments` [(first ring, last ring, material, params)] splits the side wall
    into islands (a stock with a bone fore-end cap); `closed` joins the last
    ring back to the first (a hollow barrel open at both ends).
    """
    count = len(rings[0])
    if any(len(ring) != count for ring in rings):
        raise ValueError(f"{part.name}: rings differ in length")
    ids = [[part.vert(point) for point in ring] for ring in rings]
    path = list(range(len(rings))) + ([0] if closed else [])
    spans = segments or [(0, len(path) - 1, material, params or {})]
    for first, last, seg_material, seg_params in spans:
        _side(part, rings, ids, path[first:last + 1], seg_material, {**(params or {}), **(seg_params or {})},
              edges_u)
    if not closed:
        cap_material = cap_material or material
        if caps[0]:
            _cap(part, list(reversed(ids[0])), cap_material, cap_basis[0], cap_params or {})
        if caps[1]:
            _cap(part, list(ids[-1]), cap_material, cap_basis[1], cap_params or {})
    return ids


MAX_ISLAND_M = 0.24


def _side(part, rings, ids, order, material, params, edges_u):
    """Side wall islands; a long wall is cut into chunks so no island outgrows the atlas."""
    count = len(rings[0])
    arcs, perimeters = [], []
    for index in order:
        ring = rings[index]
        acc = [0.0]
        for j in range(count):
            acc.append(acc[-1] + (ring[(j + 1) % count] - ring[j]).length)
        arcs.append(acc)
        perimeters.append(acc[-1])
    along = [0.0]
    for a, b in zip(order, order[1:]):
        step = sum((rings[b][j] - rings[a][j]).length for j in range(count)) / count
        along.append(along[-1] + max(step, 1e-4))
    # Every ring spans the island's full width: narrow rings get more texels
    # around, never empty corners. The painter recovers true arc length from
    # the perimeter profile, so patterns keep their physical size.
    width = max(perimeters)
    pattern = zlib.crc32(f"{part.name}/{order[0]}/{material}".encode()) & 0xFFFF
    shared = {**params, "perimeter": list(zip(along, perimeters)), "edges_u": list(edges_u),
              "length": along[-1], "pattern": pattern}
    chunks, start = [], 0
    for k in range(1, len(order)):
        if along[k] - along[start] > MAX_ISLAND_M and k - 1 > start:
            chunks.append((start, k - 1))
            start = k - 1
    chunks.append((start, len(order) - 1))
    for first, last in chunks:
        island = part.island(material, width, along[last] - along[first], "loft",
                             {**shared, "v_offset": along[first]})
        for k in range(first, last):
            a, b = ids[order[k]], ids[order[k + 1]]
            fa = [arc / perimeters[k] * width for arc in arcs[k]]
            fb = [arc / perimeters[k + 1] * width for arc in arcs[k + 1]]
            va, vb = along[k] - along[first], along[k + 1] - along[first]
            for j in range(count):
                n = (j + 1) % count
                uv = ((fa[j], va), (fa[j + 1], va), (fb[j + 1], vb), (fb[j], vb))
                part.faces.append(((a[j], a[n], b[n], b[j]), island, uv))


def extrude(part, outline, origin, u_axis, v_axis, thickness, material, *, chamfer=0.0008, params=None,
            cap_params=None, side_material=None):
    """A flat plate from a 2D outline (meters, in the u/v plane), centered on `origin`.

    The two large faces are planar islands aligned with (u, v), so a caller
    puts the part's long axis on `v_axis` and wood grain follows it.
    """
    outline = ccw(outline)
    normal = u_axis.cross(v_axis).normalized()
    half = thickness * 0.5
    layers = []
    if chamfer > 0.0:
        inset = offset_outline(outline, -chamfer)
        layers = [(inset, -half), (outline, -half + chamfer), (outline, half - chamfer), (inset, half)]
    else:
        layers = [(outline, -half), (outline, half)]
    rings = [[origin + u_axis * x + v_axis * y + normal * depth for x, y in shape] for shape, depth in layers]
    return loft(part, rings, side_material or material, params=params, cap_material=material,
                cap_basis=((u_axis, v_axis), (u_axis, v_axis)), cap_params=cap_params)


def tube_along(part, points, radii, material, *, count=10, up_hint=Z, start=-0.25, caps=(True, True),
               params=None, power=2.0, aspect=1.0):
    """Circular (or squared) section swept along a polyline; radii per point."""
    rings = []
    for index, point in enumerate(points):
        before = points[max(index - 1, 0)]
        after = points[min(index + 1, len(points) - 1)]
        side, up = frame(after - before, up_hint)
        radius = radii[index]
        rings.append(ring_ellipse(point, side, up, radius, radius * aspect, count, power, start))
    return loft(part, rings, material, caps=caps, params=params)


# ---------------------------------------------------------------- sockets

def socket_rotation(x_axis, y_axis, z_axis):
    """Blender quaternion whose exported glTF local axes are (x, y, z), given in Blender space.

    The exporter maps an object's local (x, y, z) to glTF (x, z, -y), so the
    empty's Blender axes must be (x, -z, y) for its glTF axes to be (x, y, z).
    """
    matrix = Matrix((x_axis, -z_axis, y_axis)).transposed()
    return matrix.to_quaternion()


def palm(position, into, toward_x):
    """ART-015 palm frame: +Y into the held surface, +X toward the little finger
    (right hand) or the thumb (left hand), +Z = X x Y along the fingers."""
    y_axis = into.normalized()
    x_axis = (toward_x - y_axis * toward_x.dot(y_axis)).normalized()
    z_axis = x_axis.cross(y_axis).normalized()
    return {"location": Vector(position), "rotation": socket_rotation(x_axis, y_axis, z_axis),
            "axes": (x_axis, y_axis, z_axis)}


def palm_fingers(position, into, fingers):
    """Palm frame from the palmar normal and the finger direction (made perpendicular to it)."""
    y_axis = into.normalized()
    z_axis = (fingers - y_axis * fingers.dot(y_axis)).normalized()
    return palm(position, y_axis, y_axis.cross(z_axis))


def sight(position, line_of_sight):
    """`socket_sight`: +Z (glTF) along the line of sight, +Y as close to up as possible."""
    z_axis = line_of_sight.normalized()
    side, up = frame(z_axis, Z)
    x_axis = up.cross(z_axis).normalized()
    return {"location": Vector(position), "rotation": socket_rotation(x_axis, up, z_axis)}


def point(position):
    return {"location": Vector(position), "rotation": None}
