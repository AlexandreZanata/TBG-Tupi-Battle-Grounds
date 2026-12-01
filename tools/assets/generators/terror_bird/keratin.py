"""Rigid keratin shells for the Terror Bird: razor-curved raptorial toe talons (no teeth!)."""

from math import cos, radians, sin, tau

from mathutils import Quaternion, Vector

from generators.theropod_sr.keratin import Shells

# Fierce curved raptorial bird talons (digits II, III, IV + rear hallux).
CLAWS = {
    "toe2": (0.074, 72.0, -4.0, 1.02),
    "toe3": (0.092, 68.0, -6.0, 1.05),
    "toe4": (0.068, 65.0, -6.0, 0.98),
    "hallux": (0.040, 78.0, -14.0, 1.0),
}
CLAW_SIDES = 5
CLAW_SEGMENTS = 4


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
    point = end - direction * radius * 0.5
    rings = []
    step = Quaternion(side, radians(-curl / CLAW_SEGMENTS))
    for segment in range(CLAW_SEGMENTS):
        fraction = segment / CLAW_SEGMENTS
        normal = side.cross(direction).normalized()
        rings.append(_ring(point, normal, side, radius * (1.0 - fraction) ** 0.78, CLAW_SIDES, 0.62))
        point = point + direction * (length / CLAW_SEGMENTS)
        direction = step @ direction
    shells.add(rings, point, prim.bones[0], "claw")


def build(prims, _warp):
    """Return curved bird talon shells (Phorusrhacos has a solid hooked beak, no teeth!)."""
    shells = Shells()
    for prim in prims:
        kind = prim.tags.get("claw")
        if kind:
            _claw(shells, prim, kind)
    return shells
