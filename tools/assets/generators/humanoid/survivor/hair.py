"""Scalp-fitted overlapping locks with a swept part and tapered temple strands."""

from math import cos, pi, sin, tau
from mathutils import Vector


def hairline(angle, outfit):
    front, temple = max(0, cos(angle)), abs(sin(angle))
    contour = 1.596 + 0.103 * front**0.78 + 0.037 * temple
    contour -= 0.015 * temple**9 + 0.006 * front * sin(2 * angle + 0.7)
    return contour + (0.004 * front if outfit == 4 else 0)


def strand_point(patch, angle, t, outfit, offset):
    bottom = hairline(angle, outfit)
    z = bottom + (1.748 - bottom) * t
    direction = Vector((sin(angle), -cos(angle), 0))
    center = Vector((0, 0.014, z))
    hit, normal, _, _ = patch.skull.ray_cast(
        center + direction * 0.18, -direction, 0.28
    )
    if hit is None:
        hit, normal = center + direction * (0.012 * (1 - t)), Vector((0, 0, 1))
    return hit + normal * offset


def build(p, a, style, outfit):
    if outfit in (1, 3, 5):
        return
    n = 48
    layers = (0, 0.2, 0.42, 0.62, 0.80, 0.91, 0.98)
    rings = []
    for t in layers:
        ring = []
        for i in range(n):
            theta = (i / n - 0.5) * tau
            lift = (
                0.0012
                + 0.0026 * sin(pi * t)
                + 0.0017 * t
                + 0.001 * cos(11 * theta - 2.5 * t) * sin(pi * t)
            )
            ring.append(p.point(strand_point(p, theta, t, outfit, lift), "head"))
        rings.append(ring)
    p.grid(rings, "hair")
    p.cap(rings[-1], "hair", False)

    count = 38 if outfit == 0 else 35
    for i in range(count):
        theta = (i / count - 0.5) * tau
        sweep = (0.42 if outfit == 0 else 0.22) + 0.14 * sin(theta * 2 + 0.36)
        lower = -0.035 - 0.085 * (0.5 + 0.5 * sin(i * 8.1))
        length = 0.86 + 0.10 * cos(i * 3.57)
        profiles = []
        for fraction, width, height in (
            (0, 0.0012, 0.00065),
            (0.18, 0.0052, 0.0018),
            (0.43, 0.0092, 0.0023),
            (0.68, 0.0082, 0.0026),
            (0.88, 0.0060, 0.0020),
            (1, 0.0018, 0.0008),
        ):
            t = lower + (length - lower) * fraction
            angle = (
                theta - sweep * (1 - fraction) ** 1.4 + 0.035 * sin(i + fraction * 3)
            )
            pt = strand_point(
                p,
                angle,
                t,
                outfit,
                0.0009 + 0.0035 * sin(pi * fraction) + 0.0014 * fraction,
            )
            profiles.append((pt, width * (0.82 + 0.18 * cos(i)), height * 0.49, "head"))
        p.tube(profiles, "filaments", 2, axis=(cos(theta), sin(theta), 0))

    if outfit == 0:
        anchor, _, _, _ = p.skull.ray_cast(
            Vector((0, 0.2, 1.680)), Vector((0, -1, 0)), 0.23
        )
        knot = []
        for offset, width, depth in (
            ((0, -0.012, 0.002), 0.020, 0.018),
            ((-0.002, 0.005, 0.003), 0.023, 0.022),
            ((-0.005, 0.019, -0.004), 0.025, 0.021),
            ((-0.006, 0.021, -0.014), 0.020, 0.016),
            ((-0.004, 0.015, -0.022), 0.009, 0.006),
        ):
            knot.append((anchor + Vector(offset), width, depth, "head"))
        p.tube(knot, "hair", 9, axis=(1, 0, 0))
