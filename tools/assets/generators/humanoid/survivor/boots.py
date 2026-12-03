"""Boot soles with a protruding welt and turned-down cuffs, fitted to the sculpted boot by marching its field."""

from math import cos, sin, tau

from mathutils import Vector

from ..skeleton import LEG

SOLE_SECTIONS = 24
CUFF_SECTIONS = 18
# Reference heights of the cuff band; the shaft's paint line and rounded top stay under it.
CUFF = (0.257, 0.300)
# Sole profile from the ground up: (height above the ground or below the sole top, outward offset).
SOLE_HEEL, SOLE_FORE = 0.031, 0.021


def _sole_top(y):
    """A raised heel block behind the arch, a thinner sole under the forefoot."""
    t = min(1.0, max(0.0, (y + 0.035) / 0.045))
    return SOLE_FORE + (SOLE_HEEL - SOLE_FORE) * t


def sole(p, field, skin, s):
    center = Vector((s * 0.104, -0.058, 0.0))
    angles = [tau * (i + 0.5) / SOLE_SECTIONS for i in range(SOLE_SECTIONS)]
    # Sample the long outline evenly: directions follow an ellipse three times as long as wide.
    directions = [Vector((0.33 * cos(a), sin(a), 0.0)).normalized() for a in angles]
    envelope = [0.0] * SOLE_SECTIONS
    for height in (0.020, 0.028, 0.038):
        origin = center + Vector((0.0, 0.0, height))
        for i, reach in enumerate(field.exits([origin] * SOLE_SECTIONS, directions, 0.22)):
            envelope[i] = max(envelope[i], reach or 0.0)
    under = [center + d * (0.6 * r) + Vector((0.0, 0.0, -0.03)) for d, r in zip(directions, envelope)]
    lifts = field.first_hit(under, [(0.0, 0.0, 1.0)] * len(under), 0.09)
    ground = min(-0.03 + t for t in lifts if t is not None)
    outline = [center + d * r for d, r in zip(directions, envelope)]
    profile = ((0.0, 0.0012), (0.0026, 0.0036), (-0.0016, 0.0036), (0.0, 0.0014), (0.0022, -0.0065))
    rings = []
    for j, (lift, offset) in enumerate(profile):
        ring = []
        for d, point in zip(directions, outline):
            top = _sole_top(point.y)
            z = ground + lift if j < 2 else top + lift
            ring.append(Vector((point.x, point.y, z)) + d * offset)
        rings.append(ring)
    weights = skin([point for ring in rings for point in ring])
    indices, k = [], 0
    for ring in rings:
        indices.append([p.point(point, weights[k + i]) for i, point in enumerate(ring)])
        k += len(ring)
    p.grid(indices, "leather")
    p.cap(indices[0], "leather", True)
    p.cap(indices[-1], "leather", False)


def cuff(p, field, skin, s):
    knee, ankle = (Vector(LEG[key]) for key in ("knee", "ankle"))
    knee.x *= s
    ankle.x *= s

    def axis(z):
        return knee.lerp(ankle, (knee.z - z) / (knee.z - ankle.z))

    angles = [tau * i / CUFF_SECTIONS for i in range(CUFF_SECTIONS)]
    directions = [Vector((cos(a), sin(a), 0.0)) for a in angles]
    envelope = [0.0] * CUFF_SECTIONS
    for height in (CUFF[0] + 0.004, (CUFF[0] + CUFF[1]) / 2, CUFF[1] - 0.003):
        for i, reach in enumerate(field.exits([axis(height)] * CUFF_SECTIONS, directions, 0.12)):
            envelope[i] = max(envelope[i], reach or 0.0)
    low, high = CUFF
    profile = ((low - 0.003, -0.0070), (low, 0.0022), (low + 0.006, 0.0044), (high - 0.004, 0.0046),
               (high, 0.0024), (high + 0.0008, -0.0065))
    rings = [[axis(z) + d * (r + offset) for d, r in zip(directions, envelope)] for z, offset in profile]
    weights = skin([point for ring in rings for point in ring])
    indices, k = [], 0
    for ring in rings:
        indices.append([p.point(point, weights[k + i]) for i, point in enumerate(ring)])
        k += len(ring)
    p.grid(indices + [indices[0]], "leather")


def build(p, field, skin):
    for s in (1, -1):
        sole(p, field, skin, s)
        cuff(p, field, skin, s)
