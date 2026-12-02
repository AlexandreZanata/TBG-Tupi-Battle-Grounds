"""Rigid keratin shells for Megatherium: colossal curved sickle foreclaws and heavy hind claws.

Each claw is a closed, outward-wound tapered curved blade rigid to `finger_l/r`
(forepaws) or `toe_l/r` (hind feet). At final length_m = 3.30 m (~2x authoring),
the central forepaw sickle claws reach ~36 cm — an unforgettable Brazilian
giant ground sloth silhouette both on all fours and reared up in combat!
"""

from math import cos, radians, sin, tau

from mathutils import Quaternion, Vector

from generators.theropod_sr.keratin import Shells

from .skeleton import FORE, HIND

CLAW_SIDES = 6
CLAW_SEGMENTS = 5


def _ring(center, normal, side, radius, sides, flatten):
    return [
        center + radius * (cos(angle) * normal + flatten * sin(angle) * side)
        for angle in (tau * index / sides for index in range(sides))
    ]


def _add_curved_claw(shells, base, direction, up_hint, length, base_r, curl_deg, bone):
    """Build one smooth curved sickle claw sweeping downward and slightly inward."""
    dir_v = direction.normalized()
    side = dir_v.cross(up_hint)
    if side.length < 1e-4:
        side = Vector((1.0, 0.0, 0.0))
    side.normalize()
    step = Quaternion(side, radians(-curl_deg / CLAW_SEGMENTS))
    point = base.copy()
    rings = []
    for seg in range(CLAW_SEGMENTS):
        frac = seg / CLAW_SEGMENTS
        normal = side.cross(dir_v).normalized()
        radius = base_r * ((1.0 - frac) ** 0.72)
        rings.append(_ring(point, normal, side, max(0.003, radius), CLAW_SIDES, 0.52))
        point = point + dir_v * (length / CLAW_SEGMENTS)
        dir_v = step @ dir_v
    shells.add(rings, point, bone, "claw")


def build():
    """Return all 12 rigid colossal sickle claws (3 per forepaw, 3 per hind foot)."""
    shells = Shells()
    for sign, side_name in ((1, "l"), (-1, "r")):
        # Forepaw colossal curved sickle claws (mounted on `finger_l` / `finger_r`):
        # Sweep forward and slightly inward like authentic Megatherium digging/slashing claws!
        fx, fy, fz = FORE["ball"]
        fore_specs = (
            # (dx_from_ball, dy, dz, yaw_inward_deg, length, base_r, curl_deg)
            (-0.036, -0.050, 0.002, 24.0, 0.165, 0.024, 62.0),  # inner giant gaff claw
            (0.004, -0.062, 0.006, 16.0, 0.195, 0.027, 66.0),   # colossal central sickle claw!
            (0.044, -0.048, 0.004, 8.0, 0.145, 0.022, 58.0),    # outer supporting claw
        )
        for dx, dy, dz, yaw_in, length, base_r, curl in fore_specs:
            base = Vector((sign * (fx + dx), fy + dy, fz + dz))
            yaw_rad = radians(sign * yaw_in)
            direction = Vector((-sin(yaw_rad), -cos(yaw_rad), 0.18)).normalized()
            _add_curved_claw(shells, base, direction, Vector((0.0, 0.0, 1.0)),
                             length, base_r, curl, f"finger_{side_name}")

        # Heavy anchoring hind claws (mounted on `toe_l` / `toe_r`):
        hx, hy, hz = HIND["ball"]
        hind_specs = (
            (-0.038, -0.056, -0.002, 12.0, 0.108, 0.022, 46.0),
            (0.002, -0.066, 0.000, 4.0, 0.128, 0.025, 48.0),
            (0.042, -0.054, -0.002, -6.0, 0.098, 0.020, 44.0),
        )
        for dx, dy, dz, yaw_in, length, base_r, curl in hind_specs:
            base = Vector((sign * (hx + dx), hy + dy, hz + dz))
            yaw_rad = radians(sign * yaw_in)
            direction = Vector((-sin(yaw_rad), -cos(yaw_rad), 0.10)).normalized()
            _add_curved_claw(shells, base, direction, Vector((0.0, 0.0, 1.0)),
                             length, base_r, curl, f"toe_{side_name}")
    return shells
