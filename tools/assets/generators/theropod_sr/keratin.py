"""Claws and teeth as small closed shells shared by the sculpt and the runtime mesh.

Thin, sharp keratin reads poorly from a distance field at sculpt resolution,
so it is swept explicitly. Each shell is closed (ART-003-I01) and rigid to
one joint, which `weights.py` reads from the shell's `bone`.
"""

from math import cos, radians, sin, tau

import numpy as np
from mathutils import Quaternion, Vector

from generators.sculpt import sdf
from .flesh import MOUTH

# (length, curl in degrees, initial pitch in degrees, base radius factor)
CLAWS = {
    "toe3": (0.070, 55.0, -8.0, 0.95),
    "toe4": (0.058, 55.0, -8.0, 0.95),
    "sickle": (0.125, 165.0, 52.0, 1.05),
    "hallux": (0.030, 60.0, -20.0, 1.0),
    "finger": (0.055, 95.0, 0.0, 1.1),
}
CLAW_SIDES = 5
CLAW_SEGMENTS = 3
TOOTH_SIDES = 4


class Shells:
    """Accumulate vertices and faces of rigid shells with their joints."""

    def __init__(self):
        self.vertices, self.faces, self.bones, self.kinds = [], [], [], []

    def add(self, rings, tip, bone, kind):
        base = len(self.vertices)
        sides = len(rings[0])
        for ring in rings:
            self.vertices.extend(tuple(point) for point in ring)
        self.vertices.append(tuple(tip))
        tip_index = len(self.vertices) - 1
        self.faces.append(tuple(base + index for index in reversed(range(sides))))
        for row in range(len(rings) - 1):
            for index in range(sides):
                following = (index + 1) % sides
                self.faces.append((base + row * sides + index, base + row * sides + following,
                                   base + (row + 1) * sides + following, base + (row + 1) * sides + index))
        last = base + (len(rings) - 1) * sides
        for index in range(sides):
            self.faces.append((last + index, last + (index + 1) % sides, tip_index))
        added = len(self.vertices) - base
        self.bones.extend([bone] * added)
        self.kinds.extend([kind] * added)


def _ring(center, normal, side, radius, sides, flatten):
    return [center + radius * (cos(angle) * normal + flatten * sin(angle) * side)
            for angle in (tau * index / sides for index in range(sides))]


def _claw(shells, prim, kind):
    length, curl, pitch, thickness = CLAWS[kind]
    start, end = Vector(prim.a), Vector(prim.b)
    direction = (end - start).normalized()
    side = direction.cross(Vector((0.0, 0.0, 1.0)))
    if side.length < 1e-3:
        side = Vector((1.0, 0.0, 0.0))
    side.normalize()
    if kind == "finger":
        # Hand claws curl back toward the palm, about the lateral axis.
        side = Vector((1.0, 0.0, 0.0)) if prim.a[0] > 0 else Vector((-1.0, 0.0, 0.0))
    direction = Quaternion(side, radians(pitch)) @ direction
    radius = prim.r2 * thickness
    point = end - direction * radius * 0.6
    rings = []
    step = Quaternion(side, radians(-curl / CLAW_SEGMENTS))
    for segment in range(CLAW_SEGMENTS):
        fraction = segment / CLAW_SEGMENTS
        normal = side.cross(direction).normalized()
        rings.append(_ring(point, normal, side, radius * (1.0 - fraction) ** 0.8, CLAW_SIDES, 0.62))
        point = point + direction * (length / CLAW_SEGMENTS)
        direction = step @ direction
    shells.add(rings, point, prim.bones[0], "claw")


def _surface_x(prims, y, z, sign):
    """March out from the midline to the head surface at (y, z)."""
    xs = np.linspace(0.0, 0.15, 151)
    points = np.stack((sign * xs, np.full_like(xs, y), np.full_like(xs, z)), axis=-1)
    distance = np.full(len(xs), 0.05)
    for prim in prims:
        if prim.group not in ("body", "jaw") or prim.subtract:
            continue
        distance = sdf.smooth_union(distance, sdf.distance(prim, points), prim.k)
    outside = np.nonzero(distance > 0.0)[0]
    return float(xs[outside[0]]) if len(outside) else 0.0


def _teeth(shells, prims, warp):
    mouth_a, mouth_b = (np.asarray(warp.point(point, "head")) for point in MOUTH)
    head = [prim for prim in prims if prim.group in ("body", "jaw") and prim.a[2] > mouth_b[2] - 0.2]
    rows = (("head", 10, 0.006, -1.0, 0.020), ("jaw", 9, -0.006, 1.0, 0.016))
    for bone, count, offset, pointing, longest in rows:
        for sign in (1, -1):
            for index in range(count):
                # Rows stop short of the mouth corner, where the runtime mesh folds.
                fraction = 0.20 + 0.74 * index / (count - 1)
                y = mouth_a[1] + (mouth_b[1] - mouth_a[1]) * fraction * 0.74
                z = mouth_a[2] + (mouth_b[2] - mouth_a[2]) * fraction * 0.74
                x = _surface_x(head, y, z + offset, sign) - 0.007 * warp.head
                size = warp.head * (0.55 + 0.45 * sin(3.1 * fraction) ** 0.7)
                base = Vector((sign * x, y, z + offset * 1.2))
                tip = base + Vector((0.0, 0.004, pointing * longest * size))
                radius = 0.0048 * size
                ring = [base + Vector((radius * cos(a), radius * 1.3 * sin(a), 0.0))
                        for a in (tau * (i + 0.5) / TOOTH_SIDES for i in range(TOOTH_SIDES))]
                if pointing < 0:
                    ring.reverse()
                shells.add([ring], tip, bone, "tooth")


def build(prims, warp):
    """Return the claw and tooth shells for the given flesh primitives."""
    shells = Shells()
    for prim in prims:
        kind = prim.tags.get("claw")
        if kind:
            _claw(shells, prim, kind)
    _teeth(shells, prims, warp)
    return shells
