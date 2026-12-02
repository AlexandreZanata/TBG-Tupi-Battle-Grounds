"""Rigid keratin shells for Irritator: oversized fishing hand claws, toe claws, and crocodilian teeth.

Each shell is a closed, outward-wound manifold rigid to one joint (ART-003-I01):
- Massive curved spinosaurid thumb gaff and slashing finger claws on both hands
- Grounded three-toed riverbank foot claws + tiny hallux
- Long interlocking conical crocodilian fishing teeth along both narrow jaws,
  with slightly enlarged grasping fangs in the terminal rosette
"""

from math import cos, radians, sin, tau

import numpy as np
from mathutils import Quaternion, Vector

from generators.sculpt import sdf
from generators.theropod_sr.keratin import Shells

from .flesh import MOUTH

# (length, curl_deg, pitch_deg, base_radius_factor)
CLAWS = {
    "thumb": (0.185, 76.0, -8.0, 1.05),
    "finger2": (0.145, 72.0, -6.0, 1.00),
    "finger3": (0.105, 68.0, -6.0, 0.96),
    "toe2": (0.068, 48.0, -6.0, 0.96),
    "toe3": (0.084, 48.0, -6.0, 0.98),
    "toe4": (0.066, 48.0, -6.0, 0.96),
    "hallux": (0.030, 54.0, -16.0, 1.0),
}
CLAW_SIDES = 5
CLAW_SEGMENTS = 4
TOOTH_SIDES = 4


def _ring(center, normal, side, radius, sides, flatten):
    return [
        center + radius * (cos(angle) * normal + flatten * sin(angle) * side)
        for angle in (tau * index / sides for index in range(sides))
    ]


def _claw(shells, prim, kind):
    length, curl, pitch, thickness = CLAWS[kind]
    start, end = Vector(prim.a), Vector(prim.b)
    direction = (end - start).normalized()
    side = direction.cross(Vector((0.0, 0.0, 1.0)))
    if side.length < 1e-3:
        side = Vector((1.0, 0.0, 0.0))
    side.normalize()
    direction = Quaternion(side, radians(pitch)) @ direction
    radius = prim.r2 * thickness
    point = end - direction * radius * 0.55
    rings = []
    step = Quaternion(side, radians(-curl / CLAW_SEGMENTS))
    for segment in range(CLAW_SEGMENTS):
        fraction = segment / CLAW_SEGMENTS
        normal = side.cross(direction).normalized()
        rings.append(_ring(point, normal, side, radius * (1.0 - fraction) ** 0.78, CLAW_SIDES, 0.62))
        point = point + direction * (length / CLAW_SEGMENTS)
        direction = step @ direction
    shells.add(rings, point, prim.bones[0], "claw")


def _surface_x(prims, y, z, sign):
    xs = np.linspace(0.0, 0.14, 141)
    points = np.stack((sign * xs, np.full_like(xs, y), np.full_like(xs, z)), axis=-1)
    distance = np.full(len(xs), 0.05)
    for prim in prims:
        if prim.group not in ("body", "jaw") or prim.subtract:
            continue
        distance = sdf.smooth_union(distance, sdf.distance(prim, points), prim.k)
    outside = np.nonzero(distance > 0.0)[0]
    return float(xs[outside[0]]) if len(outside) else 0.0


def _teeth(shells, prims, warp):
    """Interlocking conical fish-catching teeth with bold fangs in the terminal rosette."""
    mouth_a, mouth_b = (np.asarray(warp.point(point, "head")) for point in MOUTH)
    head = [prim for prim in prims if prim.group in ("body", "jaw") and prim.a[2] > mouth_b[2] - 0.25]
    rows = (("head", 13, 0.006, -1.0, 0.030), ("jaw", 11, -0.006, 1.0, 0.023))
    for bone, count, offset, pointing, longest in rows:
        for sign in (1, -1):
            for index in range(count):
                fraction = 0.16 + 0.80 * index / (count - 1)
                y = mouth_a[1] + (mouth_b[1] - mouth_a[1]) * fraction * 0.92
                z = mouth_a[2] + (mouth_b[2] - mouth_a[2]) * fraction * 0.92
                x = _surface_x(head, y, z + offset, sign) - 0.0065 * warp.head
                # Enlarged grasping fangs near the terminal rosette (fraction ~ 0.85..0.95)!
                rosette_boost = 1.28 if fraction > 0.78 else (0.62 + 0.36 * sin(3.1 * fraction) ** 0.7)
                size = warp.head * rosette_boost
                base = Vector((sign * x, y, z + offset * 1.20))
                tip = base + Vector((0.0, 0.004, pointing * longest * size))
                radius = 0.0048 * size
                ring = [
                    base + Vector((radius * cos(a), radius * 1.15 * sin(a), 0.0))
                    for a in (tau * (i + 0.5) / TOOTH_SIDES for i in range(TOOTH_SIDES))
                ]
                if pointing < 0:
                    ring.reverse()
                shells.add([ring], tip, bone, "tooth")


def build(prims, warp):
    """Return all rigid keratin shells (oversized fishing hand claws, toe claws, conical teeth)."""
    shells = Shells()
    for prim in prims:
        kind = prim.tags.get("claw")
        if kind:
            _claw(shells, prim, kind)
    _teeth(shells, prims, warp)
    return shells
