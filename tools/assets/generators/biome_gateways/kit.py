"""The shared ancestral vocabulary and closed-shell helpers used by every biome gateway.

Blender space: X across the road, -Y toward the approach, Z up. Every helper emits
closed, outward-wound shells through `GatewayModel`, so the joined primitive stays a
two-manifold (ART-003-I01). Nothing here may enter the free road |x| < ROAD_HALF
above the paving, nor the energy veil between the pylons.
"""

import math

from mathutils import Vector

from generators.ancestral_gateway.mesh import Model

from . import atlas

# Fixed by the client: veil anchor, jewel cores and the plaque that carries the lettering.
SOCKETS = {
    "socket_energy": (0, 0, 0.10),
    "socket_core_l": (-5.35, -0.92, 3.24),
    "socket_core_r": (5.50, -0.92, 2.78),
    "socket_destination": (5.66, -1.30, 1.39),
}
PYLONS = ((-1, -5.35, 3.24), (1, 5.50, 2.78))
# Half the clear road (>= 8.1 m) plus a margin; only flush paving may cross it.
ROAD_HALF = 4.2
PAVING_TOP = 0.0


class GatewayModel(Model):
    tiles = atlas.TILES
    rough = ("stone", "glyph")

    def __init__(self, mat, seed, lod, grain):
        super().__init__(mat, seed, lod >= 1)
        self.lod = lod
        self.grain = grain

    def pick(self, *counts):
        """Detail count for this LOD from a near-to-far list."""
        return counts[min(self.lod, len(counts) - 1)]


def frames(points, reference=(0.0, 0.0, 1.0)):
    """Parallel-transport frames (t, u, v) with u x v = t, so rings wind outward."""
    pts = [Vector(p) for p in points]
    out = []
    u = None
    for j, p in enumerate(pts):
        t = (pts[min(j + 1, len(pts) - 1)] - pts[max(0, j - 1)]).normalized()
        if u is None:
            ref = Vector(reference)
            if abs(t.dot(ref)) > 0.92:
                ref = Vector((1.0, 0.0, 0.0))
            u = t.cross(ref).normalized()
        else:
            u = (u - t * u.dot(t)).normalized()
        out.append((t, u, t.cross(u).normalized()))
    return pts, out


def loft(m, name, points, radii, surface, n=6, flat=1.0, wobble=0.0, horizontal=False):
    """A tapering closed tube; `flat` scales the u radius (fins and pads), `horizontal` keeps u level."""
    pts, fr = frames(points)
    rings = []
    for j, (p, (t, u, v), r) in enumerate(zip(pts, fr, radii)):
        if horizontal:
            u = t.cross(Vector((0, 0, 1)))
            u = u.normalized() if u.length > 1e-4 else Vector((1, 0, 0))
            v = t.cross(u).normalized()
        ring = []
        for i in range(n):
            a = i * math.tau / n
            k = 1 + (m.rng.uniform(-wobble, wobble) if wobble else 0)
            f = flat[j] if isinstance(flat, (list, tuple)) else flat
            ring.append(p + (u * math.cos(a) * f + v * math.sin(a)) * max(r, 0.004) * k)
        rings.append(ring)
    return m.rings(name, rings, surface)


def prism(m, name, cx, cy, z0, z1, r, surface, sides=6, spin=0.0, chamfer=0.06, lean=(0.0, 0.0), squash=1.0,
          tilt=(0.0, 0.0)):
    """A chamfered polygonal drum; hexagons make basalt columns, squash flattens slabs, tilt rakes the top."""
    lx, ly = lean
    tx, ty = tilt
    levels = [(1.0, z0), (1.0, z1 - chamfer), (0.84, z1)] if not m.distant and chamfer else [(1.0, z0), (0.95, z1)]
    rings = []
    for scale, z in levels:
        dz = z - z0
        ring = []
        for i in range(sides):
            a = spin + i * math.tau / sides
            k = 1 + m.rng.uniform(-0.035, 0.035)
            ox, oy = math.cos(a) * r * scale * k, math.sin(a) * r * scale * squash * k
            rake = (tx * ox + ty * oy) if z > z0 + 1e-6 else 0.0
            ring.append((cx + lx * dz + ox, cy + ly * dz + oy, z + rake))
        rings.append(ring)
    return m.rings(name, rings, surface)


def crystal(m, x, z, face=-0.62, housing="glyph"):
    """The jewel seat every gateway shares: spindle, patinated hub, chased bearing and quartz heart.

    `face` is the pylon's front (Blender -Y) at the jewel; the carved collar stands just proud of it.
    """
    if m.lod <= 2:
        m.band("Carved jewel collar", (x, face - 0.05, z), 0.62, 0.17, 0.16, housing, 16)
    m.beam("Spindle and bearings", (x, -0.28, z), (x, -0.80, z), 0.34, housing, m.pick(9, 7, 6, 5), 0.32)
    if m.lod <= 2:
        m.band("Patinated gyroscope hub", (x, -0.77, z), 0.42, 0.135, 0.13, "verdigris", 16)
    if m.lod <= 1:
        m.band("Chased bronze bearing", (x, -0.836, z), 0.31, 0.052, 0.09, "bronze", 16)
    sides = 7 if m.lod <= 1 else 5
    axis = [(x + 0.277 * math.cos(i * math.tau / sides), -0.84, z + 0.33 * math.sin(i * math.tau / sides))
            for i in range(sides)]
    m.mesh("Fractured turquoise heart", [*axis, (x - 0.045, -0.99, z + 0.05)],
           [tuple(range(sides - 1, -1, -1))] + [(i, (i + 1) % sides, sides) for i in range(sides)], "quartz")
    for i in range(m.pick(3, 3, 0)):
        a = i * math.tau / 3 + 0.35
        u, v = math.cos(a), math.sin(a)
        m.beam("Split bronze collet", (x + 0.36 * u, -0.79, z + 0.36 * v), (x + 0.25 * u, -0.93, z + 0.25 * v),
               0.05, "bronze", 5, 0.030)
    for i in range(m.pick(6, 3, 0)):
        a = i * math.tau / 6 + 0.2
        p = (x + 0.55 * math.cos(a), face + 0.02, z + 0.55 * math.sin(a))
        m.beam("Collar index pin", p, (p[0], face - 0.17, p[2]), 0.032, "bronze", 5)


def vein(m, points):
    """The paired bronze and quartz inlay that carries energy from the footing to the jewel."""
    if m.lod >= 2:
        return
    for offset, surface in ((-0.05, "bronze"), (0.05, "quartz")):
        pts = [(x + offset, y, z) for x, y, z in points]
        loft(m, "Inlaid energy vein", pts, [0.042] * (len(pts) - 1) + [0.018], surface, m.pick(5, 4))


def clamps(m, x, y, zs, width, depth, spin=0.0):
    """Thin bronze and verdigris girdles; dropped beyond LOD1, where merged courses would show their tips."""
    for k, z in enumerate(zs if m.lod <= 1 else ()):
        m.block("Riven bronze retaining clamp", (x, y, z), (width, depth, 0.095),
                "verdigris" if k % 2 else "bronze", 0.13, spin + 0.03 * k)


def glyph_band(m, x, y, z, width, depth, height=0.34, spin=0.0):
    """A proud frieze course in the shared script; the atlas tile carries the incised marks."""
    m.block("Ancestral glyph frieze", (x, y, z), (width, depth, height), "glyph", 0.07, spin)


def plaque(m, supports):
    """Destination tablet: identical 2.67 x 0.60 m surround and 2.4 x 0.44 m board on every gateway."""
    x, z = 5.66, 1.39
    for offset in (-0.85, 0.85):
        supports(m, x + offset)
    for name, y, w, h, surface in (
        ("Hammered tablet surround", -1.205, 2.67, 0.60, "bronze"),
        ("Replaceable road inscription", -1.258, 2.55, 0.48, "plank"),
    ):
        outline = [
            (x - w / 2 + 0.10, z - h / 2),
            (x + w / 2 - 0.12, z - h / 2),
            (x + w / 2, z - 0.055),
            (x + w / 2 - 0.07, z + h / 2),
            (x - w / 2 + 0.09, z + h / 2),
            (x - w / 2, z + 0.09),
        ]
        m.relief(name, outline, y, 0.074, surface)


def paving(m, surface="stone"):
    """Flush ancient road setts between the pylons: their tops stay at or below the ground."""
    count = m.pick(9, 5, 0)
    for k in range(count):
        px = -3.6 + 7.2 * k / max(1, count - 1) + m.rng.uniform(-0.15, 0.15)
        py = m.rng.uniform(-1.1, 1.1)
        h = 0.12
        m.block("Sunken road sett", (px, py, PAVING_TOP - h / 2 - 0.004), (0.72, 0.66, h),
                "glyph" if k % 3 == 1 else surface, 0.16, m.rng.uniform(-0.25, 0.25))


def tuft(m, x, y, z, count, length, surface="moss", width=0.07, droop=0.75):
    spin = m.rng.uniform(0, math.tau)
    for j in range(count):
        a = spin + j * math.tau / count + m.rng.uniform(-0.2, 0.2)
        flat_frond(m, (x, y, z), a, length * m.rng.uniform(0.75, 1.15), droop, width, surface)


def flat_frond(m, base, angle, length, droop, width, surface):
    """An arching ribbon blade: wide across, thin through, closed at both ends."""
    bx, by, bz = base
    u, v = math.cos(angle), math.sin(angle)
    steps = m.pick(3, 3, 2)
    pts = []
    for j in range(steps + 1):
        t = j / steps
        pts.append(Vector((bx + u * length * t, by + v * length * t, bz + length * (0.95 * t - droop * t * t))))
    side = Vector((-v, u, 0.0))
    rings = []
    for j, p in enumerate(pts):
        t = j / steps
        tangent = (pts[min(j + 1, steps)] - pts[max(0, j - 1)]).normalized()
        normal = tangent.cross(side).normalized()
        w = max(width * math.sin(math.pi * min(0.92, 0.18 + t * 0.82)), 0.006)
        th = max(0.012 * (1 - 0.7 * t), 0.005)
        # Diamond cross-section: side, up, -side, down, wound about the tangent.
        ring = [p + side * w, p - normal * th, p - side * w, p + normal * th]
        if tangent.dot((ring[0] - p).cross(ring[1] - p)) < 0:
            ring.reverse()
        rings.append(ring)
    return m.rings("Frond blade", rings, surface)


def spline(keys, samples):
    """Catmull-Rom through key points (tuples of any equal length), `samples` segments in total."""
    keys = [tuple(k) for k in keys]
    padded = [keys[0], *keys, keys[-1]]
    out = []
    spans = len(keys) - 1
    for i in range(samples + 1):
        f = i / samples * spans
        j = min(int(f), spans - 1)
        t = f - j
        p0, p1, p2, p3 = padded[j], padded[j + 1], padded[j + 2], padded[j + 3]
        out.append(tuple(
            0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (-a + 3 * b - 3 * c + d) * t ** 3)
            for a, b, c, d in zip(p0, p1, p2, p3)))
    return out


def flange(m, name, tops, thick_top, thick_base, surface, floor=-0.08):
    """A buttress wall under a curve: each top point (x, y, z) drops to the floor; base flares wider."""
    rings = []
    count = len(tops)
    for j, top in enumerate(tops):
        p = Vector(top)
        q = Vector(tops[min(j + 1, count - 1)]) - Vector(tops[max(0, j - 1)])
        q.z = 0
        q = q.normalized() if q.length > 1e-6 else Vector((1, 0, 0))
        side = Vector((-q.y, q.x, 0))
        taper = 1 - 0.6 * j / max(1, count - 1)
        a, b = thick_top * taper / 2, thick_base * taper / 2
        base = Vector((p.x, p.y, floor))
        ring = [p + side * a, base + side * b, base - side * b, p - side * a]
        if q.dot((ring[0] - p).cross(ring[1] - p)) < 0:
            ring.reverse()
        rings.append(ring)
    return m.rings(name, rings, surface)
