"""Rigid keratin shells for Carnotaurus: twin brow horn sheaths, heavy toe claws, and teeth.

Each shell is a closed, outward-wound manifold rigid to one joint (ART-003-I01):
- Twin supraorbital horns sweep upward and outward with a slightly flattened oval
  cross-section and slight backward-upward bull curve (rigid to `head`).
- Heavy grounded abelisaurid toe claws on digits II, III, IV + tiny hallux.
- Stout serrated upper and lower teeth.
"""

from math import cos, radians, sin, tau

import numpy as np
from mathutils import Quaternion, Vector

from generators.sculpt import sdf
from generators.theropod_sr.keratin import Shells

from .flesh import HORN_BASE, HORN_MID, HORN_TIP, MOUTH

# (length, curl_deg, pitch_deg, base_radius_factor)
CLAWS = {
    "toe2": (0.072, 48.0, -6.0, 0.96),
    "toe3": (0.088, 48.0, -6.0, 0.98),
    "toe4": (0.070, 48.0, -6.0, 0.96),
    "hallux": (0.032, 55.0, -18.0, 1.0),
}
CLAW_SIDES = 5
CLAW_SEGMENTS = 3
HORN_SIDES = 10
HORN_SEGMENTS = 8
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
        rings.append(_ring(point, normal, side, radius * (1.0 - fraction) ** 0.78, CLAW_SIDES, 0.68))
        point = point + direction * (length / CLAW_SEGMENTS)
        direction = step @ direction
    shells.add(rings, point, prim.bones[0], "claw")


def _brow_horns(shells, warp):
    """Single smooth, unbroken swept bull-horn keratin sheath crowning each supraorbital boss."""
    for sign in (1, -1):
        base = warp.point((sign * HORN_BASE[0], HORN_BASE[1], HORN_BASE[2]), "head")
        mid = warp.point((sign * HORN_MID[0], HORN_MID[1], HORN_MID[2]), "head")
        tip = warp.point((sign * HORN_TIP[0], HORN_TIP[1], HORN_TIP[2]), "head")
        # Anchor slightly inside the brow boss and sweep monotonically to a sharp bull tip -> zero step!
        p0 = base.lerp(mid, 0.14)
        p1 = mid
        p2 = tip
        r0 = warp.radius(0.055, "head")

        rings = []
        for step in range(HORN_SEGMENTS):
            t = step / HORN_SEGMENTS
            u = 1.0 - t
            center = (u * u) * p0 + (2.0 * u * t) * p1 + (t * t) * p2
            tangent = (2.0 * u * (p1 - p0) + 2.0 * t * (p2 - p1)).normalized()
            fore = Vector((0.0, -1.0, 0.0))
            side = tangent.cross(fore).normalized()
            normal = side.cross(tangent).normalized()
            # Smooth continuous power taper from wide flared base to sharp tip.
            radius = r0 * ((1.0 - t) ** 0.90)
            rings.append(_ring(center, normal, side, max(0.004, radius), HORN_SIDES, 0.78))
        shells.add(rings, p2, "head", "horn")


def _surface_x(prims, y, z, sign):
    xs = np.linspace(0.0, 0.19, 191)
    points = np.stack((sign * xs, np.full_like(xs, y), np.full_like(xs, z)), axis=-1)
    distance = np.full(len(xs), 0.06)
    for prim in prims:
        if prim.group not in ("body", "jaw") or prim.subtract:
            continue
        distance = sdf.smooth_union(distance, sdf.distance(prim, points), prim.k)
    outside = np.nonzero(distance > 0.0)[0]
    return float(xs[outside[0]]) if len(outside) else 0.0


def _teeth(shells, prims, warp):
    mouth_a, mouth_b = (np.asarray(warp.point(point, "head")) for point in MOUTH)
    head = [prim for prim in prims if prim.group in ("body", "jaw") and prim.a[2] > mouth_b[2] - 0.28]
    rows = (("head", 9, 0.007, -1.0, 0.025), ("jaw", 8, -0.007, 1.0, 0.020))
    for bone, count, offset, pointing, longest in rows:
        for sign in (1, -1):
            for index in range(count):
                fraction = 0.22 + 0.72 * index / (count - 1)
                y = mouth_a[1] + (mouth_b[1] - mouth_a[1]) * fraction * 0.78
                z = mouth_a[2] + (mouth_b[2] - mouth_a[2]) * fraction * 0.78
                x = _surface_x(head, y, z + offset, sign) - 0.009 * warp.head
                size = warp.head * (0.58 + 0.42 * sin(3.1 * fraction) ** 0.7)
                base = Vector((sign * x, y, z + offset * 1.25))
                tip = base + Vector((0.0, 0.004, pointing * longest * size))
                radius = 0.0058 * size
                ring = [
                    base + Vector((radius * cos(a), radius * 1.35 * sin(a), 0.0))
                    for a in (tau * (i + 0.5) / TOOTH_SIDES for i in range(TOOTH_SIDES))
                ]
                if pointing < 0:
                    ring.reverse()
                shells.add([ring], tip, bone, "tooth")


def build(prims, warp):
    """Return all rigid keratin shells (brow horns, heavy toe claws, teeth)."""
    shells = Shells()
    for prim in prims:
        kind = prim.tags.get("claw")
        if kind:
            _claw(shells, prim, kind)
    _brow_horns(shells, warp)
    _teeth(shells, prims, warp)
    return shells
