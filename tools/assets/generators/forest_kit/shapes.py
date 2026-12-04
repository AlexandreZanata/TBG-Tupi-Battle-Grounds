"""Seeded distance-field shapes of the Ancestral Forest kit: faceted boulders and fallen logs.

Vegetation is grown elsewhere (tree_grower, understory, groundcover); rocks are faceted
boulders and logs have cut ends and stubs.
"""

import random
from math import cos, sin, tau

from generators.sculpt.sdf import Prim


def _rng(seed):
    return random.Random(seed)


def rock(params, seed):
    """Angular fractured South American basalt/sandstone boulder outcrop with crisp cleavage planes."""
    rng = _rng(seed)
    size = params["size_m"]
    prims = []
    # Main heavy angular boulder core + 3 interlocking shoulder/talus stones embedded in the earth.
    cores = (
        (0.0, 0.0, 0.34, 0.62, 0.48, 0.44),
        (0.32, 0.14, 0.24, 0.44, 0.38, 0.32),
        (-0.28, -0.16, 0.22, 0.42, 0.36, 0.28),
        (0.08, -0.30, 0.16, 0.36, 0.30, 0.22),
    )
    rot0 = rng.uniform(0, tau)
    for cx, cy, cz, rx, ry, rz in cores:
        a = rot0 + rng.uniform(-0.35, 0.35)
        ca, sa = cos(rot0), sin(rot0)
        wx = (cx * ca - cy * sa) * size
        wy = (cx * sa + cy * ca) * size
        prims.append(Prim(
            "ellipsoid",
            (wx, wy, cz * size),
            radii=(rx * size * rng.uniform(0.90, 1.12), ry * size * rng.uniform(0.90, 1.12), rz * size * rng.uniform(0.92, 1.10)),
            axis=(cos(a), sin(a), rng.uniform(-0.18, 0.18)),
            k=0.045 * size,
        ))
    # 11 crisp geological cleavage & fracture planes (sharp chiseled edges, ZERO smooth pillow look!)
    for index in range(11):
        angle = rot0 + index * tau / 11 + rng.uniform(-0.22, 0.22)
        slope = rng.uniform(0.28, 0.96) if index < 8 else rng.uniform(0.08, 0.34)
        normal = (cos(angle) * slope, sin(angle) * slope, (1.0 - slope * slope) ** 0.5)
        distance = rng.uniform(0.30, 0.50) * size if index < 8 else rng.uniform(0.42, 0.58) * size
        prims.append(Prim("plane", tuple(n * distance for n in normal), axis=normal, k=0.026 * size, subtract=True))
    # Flat embedded base sunk slightly below grade so rocks sit grounded on slopes.
    prims.append(Prim("plane", (0.0, 0.0, -0.10 * size), axis=(0.0, 0.0, -1.0), k=0.015 * size, subtract=True))
    return prims, {}


def log(params, seed):
    """Gnarled weathered fallen rainforest trunk with root flare, jagged split end & broken stubs."""
    rng = _rng(seed)
    length = params["length_m"]
    s = length / 3.2
    radius = 0.27 * s
    half = length * 0.5
    # Gently crooked 3-segment fallen trunk with flared buttress end at -X and tapered crown at +X.
    p0 = (-half, -0.06 * s, radius * 0.80)
    p1 = (-half * 0.25, 0.05 * s, radius * 0.74)
    p2 = (half * 0.40, -0.04 * s, radius * 0.68)
    p3 = (half, 0.03 * s, radius * 0.58)
    prims = [
        Prim("cone", p0, p1, radius * 1.18, radius * 0.96, k=0.03 * s, tags={"bark": True}),
        Prim("cone", p1, p2, radius * 0.96, radius * 0.86, k=0.03 * s, tags={"bark": True}),
        Prim("cone", p2, p3, radius * 0.86, radius * 0.72, k=0.03 * s, tags={"bark": True}),
    ]
    # 2 gnarled root-flare spurs hugging the dirt at the fallen base end (-X)
    for sign in (-1.0, 1.0):
        prims.append(Prim(
            "cone",
            (-half * 0.82, -0.04 * s, radius * 0.85),
            (-half * 1.06, sign * 0.34 * s, radius * 0.22),
            radius * 0.42, radius * 0.16, k=0.06 * s, tags={"bark": True},
        ))
    # 3 broken crooked limb stubs jutting organically along the fallen trunk
    stub_specs = ((-0.42, 0.85, 0.46), (0.12, 2.25, 0.38), (0.55, 1.15, 0.34))
    for xf, ang, reach in stub_specs:
        x = xf * half
        tip = (x + 0.18 * s, reach * cos(ang) * s, radius * 0.78 + reach * sin(ang) * s)
        prims.append(Prim("cone", (x, 0.0, radius * 0.72), tip, radius * 0.30, radius * 0.14, k=0.045 * s, tags={"bark": True}))
    # 4 flattened polypore shelf fungi sprouting along the damp shaded side!
    for f_i in range(4):
        fx = (-0.35 + f_i * 0.24) * half
        prims.append(Prim(
            "ellipsoid",
            (fx, radius * 0.88, radius * (0.68 + 0.16 * (f_i % 2))),
            radii=(0.11 * s, 0.13 * s, 0.028 * s),
            axis=(0.0, 1.0, 0.0), k=0.012 * s, tags={"bark": True},
        ))
    # Jagged angled split cuts on both ends + grounded lower flat base
    prims.append(Prim("plane", (half - 0.06 * s, 0.0, 0.0), axis=(0.94, 0.18, 0.28), k=0.008 * s, subtract=True))
    prims.append(Prim("plane", (half - 0.09 * s, 0.0, 0.0), axis=(0.88, -0.35, -0.32), k=0.008 * s, subtract=True))
    prims.append(Prim("plane", (-half - 0.04 * s, 0.0, 0.0), axis=(-0.96, -0.15, 0.22), k=0.010 * s, subtract=True))
    prims.append(Prim("plane", (0.0, 0.0, -0.05 * s), axis=(0.0, 0.0, -1.0), k=0.015 * s, subtract=True))
    return prims, {"radius": radius}
