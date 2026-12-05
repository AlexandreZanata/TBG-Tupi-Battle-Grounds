"""Scalp-fitted overlapping locks with a swept part and tapered temple strands, and the women's updos.

The scout gathers her hair into a three-strand braid down her back, the storekeeper into a coiled bun at
the nape. Both are lobed hair tubes fitted to the skull and the back, weighted from the head down the
neck so they follow a turned head and a bent back.
"""

from math import cos, pi, sin, tau

import numpy as np
from mathutils import Vector


def hairline(angle, outfit, female=0.0):
    """Height of the scalp edge around the head; the female hairline keeps rounded temples.

    Works on scalars and on arrays of angles, so the face paint draws the same edge.
    """
    front, temple = np.maximum(0, np.cos(angle)), np.abs(np.sin(angle))
    back = np.clip((-np.cos(angle) - 0.6) / 0.4, 0, 1)
    contour = 1.596 + 0.103 * front**0.78 + 0.037 * temple
    contour -= (1 - female) * 0.015 * temple**9 + 0.006 * front * np.sin(2 * angle + 0.7) + 0.004 * female * front
    # Long gathered hair covers the nape down to where it is tied.
    contour -= 0.028 * female * back**1.5
    return contour + (0.004 * front if outfit == 4 else 0)


def strand_point(patch, angle, t, outfit, offset, female=0.0):
    bottom = float(hairline(angle, outfit, female))
    z = bottom + (1.748 - bottom) * t
    direction = Vector((sin(angle), -cos(angle), 0))
    center = Vector((0, 0.014, z))
    hit, normal, _, _ = patch.skull.ray_cast(
        center + direction * 0.18, -direction, 0.28
    )
    if hit is None:
        hit, normal = center + direction * (0.012 * (1 - t)), Vector((0, 0, 1))
    return hit + normal * offset


def _back_of_skull(p, z):
    hit, _, _, _ = p.skull.ray_cast(Vector((0, 0.25, z)), Vector((0, -1, 0)), 0.30)
    return hit.y if hit is not None else 0.095


def _carried(z):
    """Skin of a lock hanging at height `z`: the head above the nape, then the neck, then the upper back."""
    head = min(1.0, max(0.0, (z - 1.53) / 0.07))
    back = min(1.0, max(0.0, (1.50 - z) / 0.09))
    neck = max(0.0, 1.0 - head - back)
    return [(bone, w) for bone, w in (("head", head), ("neck", neck), ("spine_03", back)) if w > 0]


def braid(p, field):
    """A three-strand braid from the occiput down to the shoulder blades, with a leather tie and a tuft."""
    stations = []
    top, bottom = 1.615, 1.300
    count = 34
    for j in range(count):
        t = j / (count - 1)
        z = top + (bottom - top) * t
        taper = 1 - 0.38 * t
        # Each crossing strand swells the braid on alternate sides.
        phase = 2 * pi * j / 4
        width = 0.0145 * taper * (0.86 + 0.14 * abs(cos(phase)))
        depth = 0.0105 * taper * (0.88 + 0.12 * abs(sin(phase)))
        if z > 1.585:
            surface = _back_of_skull(p, z)
        else:
            reach = field.first_hit([(0.0, 0.35, z)], [(0.0, -1.0, 0.0)], 0.35)[0]
            surface = 0.35 - reach if reach is not None else 0.10
        y = surface + depth + 0.0025
        x = 0.0035 * sin(phase) + 0.006 * t
        stations.append((Vector((x, y, z)), width, depth, _carried(z)))
    p.tube(stations, "hair", 5, axis=(1, 0, 0))
    end = stations[-1][0]
    p.tube([(end + Vector((0, 0.001, 0.006)), 0.0098, 0.0072, _carried(end.z)),
            (end + Vector((0, 0.001, -0.004)), 0.0102, 0.0076, _carried(end.z)),
            (end + Vector((0, 0.001, -0.012)), 0.0092, 0.0068, _carried(end.z))], "leather", 8, axis=(1, 0, 0))
    tuft = []
    for k, (drop, w) in enumerate(((0.010, 0.0080), (0.024, 0.0105), (0.040, 0.0090), (0.054, 0.0030))):
        tuft.append((end + Vector((0.002 * k, 0.002 + 0.001 * k, -drop)), w, w * 0.72, _carried(end.z)))
    p.tube(tuft, "hair", 5, axis=(1, 0, 0))


def bun(p):
    """A coiled bun low on the back of the head, held by a wooden pin."""
    z0 = 1.618
    y0 = _back_of_skull(p, z0)
    turns, steps = 1.75, 44
    coil = []
    for j in range(steps):
        s = j / (steps - 1)
        a = tau * turns * s
        radius = 0.025 * (1 - 0.55 * s)
        section = 0.0115 * (1 - 0.30 * s) * (0.94 + 0.06 * sin(9 * a))
        center = Vector((radius * cos(a), y0 + 0.012 + 0.010 * s, z0 + 0.86 * radius * sin(a)))
        coil.append((center, section, section * 0.92, "head"))
    p.tube(coil, "hair", 6, axis=(0, 1, 0))
    p.tube([(Vector((0, y0 + 0.004, z0)), 0.016, 0.013, "head"),
            (Vector((0, y0 + 0.016, z0)), 0.018, 0.015, "head"),
            (Vector((0, y0 + 0.024, z0)), 0.008, 0.006, "head")], "hair", 8, axis=(1, 0, 0))
    p.tube([(Vector((-0.040, y0 + 0.020, z0 + 0.020)), 0.0026, 0.0026, "head"),
            (Vector((0.0, y0 + 0.026, z0)), 0.0028, 0.0028, "head"),
            (Vector((0.042, y0 + 0.022, z0 - 0.021)), 0.0018, 0.0018, "head")], "leather", 6, axis=(0, 1, 0))


def build(p, a, style, outfit, field=None):
    # Outfit 6 is the Living Identity canonical: a bald scalp; hair comes from the identity modules.
    if outfit in (1, 3, 5, 6):
        return
    female = a.get("female", 0.0)
    n = 48
    layers = (0, 0.2, 0.42, 0.62, 0.80, 0.91, 0.98)
    rings = []
    # Long hair gathered back stands a little further off the scalp than a short crop.
    volume = 1 + 0.5 * female
    for t in layers:
        ring = []
        for i in range(n):
            theta = (i / n - 0.5) * tau
            # The shell thins to nothing at the hairline so its edge is not a ledge.
            # Gathered hair lies flat at the hairline and gains its volume over the crown.
            lift = (
                0.0004 + 0.0008 * min(1.0, t / 0.2)
                + 0.0026 * sin(pi * t) ** (1 + female) * volume
                + 0.0017 * t
                + 0.001 * cos(11 * theta - 2.5 * t) * sin(pi * t)
            )
            ring.append(p.point(strand_point(p, theta, t, outfit, lift, female), "head"))
        rings.append(ring)
    p.grid(rings, "hair")
    p.cap(rings[-1], "hair", False)

    count = 38 if outfit == 0 else 35
    for i in range(count):
        theta = (i / count - 0.5) * tau
        # Hair gathered into a braid or bun is combed straight back; the explorer's crop is swept.
        sweep = (0.42 if outfit == 0 else 0.22 - 0.12 * female) + 0.14 * (1 - 0.5 * female) * sin(theta * 2 + 0.36)
        # Cropped locks fall over the hairline; gathered hair starts at it and runs back.
        spread = 0.5 + 0.5 * sin(i * 8.1)
        lower = (-0.035 - 0.085 * spread) * (1 - female) + (0.06 + 0.20 * spread) * female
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
                0.0009 + 0.0035 * sin(pi * fraction) ** (1 + female) * volume + 0.0014 * fraction,
                female,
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
    elif outfit == 2 and field is not None:
        braid(p, field)
    elif outfit == 4:
        bun(p)
