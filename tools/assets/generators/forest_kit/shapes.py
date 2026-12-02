"""Seeded shapes of the Ancestral Forest kit: distance-field masses and small meshes.

Trees carry plank buttress roots and a clumped canopy (tropical South
American forest), rocks are faceted boulders, logs have cut ends and stubs.
Ferns and grass are explicit closed blades colored per vertex.
"""

import random
from math import cos, pi, radians, sin, tau

from generators.sculpt.sdf import Prim


def _rng(seed):
    return random.Random(seed)


def tree(params, seed):
    """Trunk, buttresses, branches and canopy for a tree `height_m` tall."""
    rng = _rng(seed)
    height = params["height_m"]
    canopy = params["canopy_scale"]
    lean = radians(params["lean_deg"])
    heading = rng.uniform(0, tau)
    s = height / 10.0
    tilt = (sin(lean) * cos(heading), sin(lean) * sin(heading))

    def axis(z):
        bend = 0.18 * s * sin(z / height * pi)
        return (tilt[0] * z + bend * cos(heading + 1.3), tilt[1] * z + bend * sin(heading + 1.3), z)

    prims = []
    heights = (-0.3, 1.8, 3.8, 5.6, 6.6)
    radii = (0.46, 0.40, 0.34, 0.28, 0.22)
    for (z0, r0), (z1, r1) in zip(zip(heights, radii), list(zip(heights, radii))[1:]):
        prims.append(Prim("cone", axis(z0 * s), axis(z1 * s), r0 * s, r1 * s, k=0.04 * s, tags={"bark": True}))
    for index in range(5):
        angle = heading + index * tau / 5 + rng.uniform(-0.3, 0.3)
        reach = rng.uniform(1.0, 1.45) * s
        top = (0.28 * s * cos(angle), 0.28 * s * sin(angle), rng.uniform(1.0, 1.5) * s)
        foot = (reach * cos(angle), reach * sin(angle), -0.12 * s)
        prims.append(Prim("cone", top, foot, 0.22 * s, 0.05 * s, aspect=(1.0, 0.32), up=(-sin(angle), cos(angle), 0),
                          k=0.12 * s, tags={"bark": True}))
    crown = axis(6.4 * s)
    for index in range(4):
        angle = heading + index * tau / 4 + rng.uniform(-0.4, 0.4)
        tip = (crown[0] + 1.9 * s * canopy * cos(angle), crown[1] + 1.9 * s * canopy * sin(angle),
               crown[2] + rng.uniform(1.0, 1.9) * s)
        prims.append(Prim("cone", axis(5.4 * s), tip, 0.19 * s, 0.11 * s, k=0.08 * s, tags={"bark": True}))
    center = (crown[0], crown[1], crown[2] + 1.3 * s)
    # An umbrella crown: many overlapping lobes, wider than tall.
    count = 22
    for index in range(count):
        angle = index * tau / count * 3.7 + rng.uniform(-0.35, 0.35)
        radial = (0.25 + 0.75 * rng.random() ** 0.7) * 2.9 * s * canopy
        z = center[2] + rng.uniform(-0.7, 1.2) * s * canopy - 0.12 * radial
        size = rng.uniform(0.85, 1.35) * s * canopy
        prims.append(Prim("ellipsoid", (center[0] + radial * cos(angle), center[1] + radial * sin(angle), z),
                          radii=(size, size, size * 0.70), axis=(0, 1, 0), k=0.40 * s, tags={"leaves": True}))
    prims.append(Prim("ellipsoid", (center[0], center[1], center[2] + 1.3 * s * canopy),
                      radii=(1.7 * s * canopy,) * 2 + (1.0 * s * canopy,), axis=(0, 1, 0), k=0.45 * s,
                      tags={"leaves": True}))
    return prims, {"canopy_base": crown[2] - 0.4 * s}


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


def shrub(params, seed):
    rng = _rng(seed)
    size = params["size_m"]
    prims = []
    for index in range(7):
        angle = rng.uniform(0, tau)
        radial = rng.uniform(0.0, 0.42) * size
        radius = rng.uniform(0.26, 0.40) * size
        prims.append(Prim("ellipsoid", (radial * cos(angle), radial * sin(angle), rng.uniform(0.25, 0.55) * size),
                          radii=(radius, radius, radius * 0.8), axis=(0, 1, 0), k=0.18 * size,
                          tags={"leaves": True}))
    prims.append(Prim("plane", (0.0, 0.0, -0.05), axis=(0.0, 0.0, -1.0), k=0.03, subtract=True))
    return prims, {}


def _blade(base, direction, side, length, width, segments, droop, sides=3, thickness=0.35):
    """Closed tapered blade rings from base to tip, arching by `droop` radians."""
    from mathutils import Quaternion, Vector
    direction = Vector(direction).normalized()
    side = Vector(side).normalized()
    normal = side.cross(direction).normalized()
    point = Vector(base)
    rings = []
    for segment in range(segments):
        fraction = segment / segments
        half = width * (1.0 - fraction) ** 0.7 * (0.65 + 1.3 * fraction * (1 - fraction))
        ring = []
        for index in range(sides):
            angle = tau * index / sides
            ring.append(point + side * cos(angle) * half + normal * sin(angle) * half * thickness)
        rings.append(ring)
        point = point + direction * (length / segments)
        direction = Quaternion(side, -droop / segments) @ direction
    return rings, point


def fern(params, seed):
    rng = _rng(seed)
    size = params["size_m"]
    blades = []
    count = 7
    for index in range(count):
        angle = index * tau / count + rng.uniform(-0.25, 0.25)
        rise = rng.uniform(0.55, 0.9)
        direction = (cos(angle) * (1 - rise * 0.5), sin(angle) * (1 - rise * 0.5), rise)
        side = (-sin(angle), cos(angle), 0.0)
        blades.append(_blade((0.0, 0.0, 0.02), direction, side, size * rng.uniform(0.75, 1.0), 0.085 * size,
                             2, rng.uniform(1.4, 2.0)))
    return blades


def grass(params, seed):
    """Lush 22-blade 3-segment arching tropical meadow grass clump (closed shells)."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(22):
        angle = index * tau / 22 + rng.uniform(-0.22, 0.22)
        offset = rng.uniform(0.01, 0.22)
        lean = rng.uniform(0.24, 0.78)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.03)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.55, 1.16),
                             rng.uniform(0.015, 0.025), 3, rng.uniform(0.55, 1.25),
                             sides=3, thickness=0.38))
    return blades


def flower(params, seed):
    """Lush 12-blade grass tuft topped with 6 graceful multi-petal wildflowers."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(12):
        angle = index * tau / 12 + rng.uniform(-0.24, 0.24)
        offset = rng.uniform(0.01, 0.14)
        lean = rng.uniform(0.30, 0.72)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.025)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.52, 0.88),
                             0.016, 3, rng.uniform(0.55, 1.05), sides=3, thickness=0.40))
    blossoms = []
    for index in range(6):
        angle = index * tau / 6 + rng.uniform(-0.32, 0.32)
        offset = rng.uniform(0.02, 0.14)
        lean = rng.uniform(0.16, 0.44)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.025)
        stem = _blade(base, direction, side, height * rng.uniform(0.76, 1.18),
                      0.008, 3, rng.uniform(0.28, 0.58), sides=3, thickness=0.75)
        blades.append(stem)
        tip = stem[1]
        blossoms.append((tuple(tip), rng.uniform(0.032, 0.046), index % 2 == 0, angle))
    return blades, blossoms


def reed(params, seed):
    """Shoreline pond reeds: 16 tall slender sedge blades + 3 dark-brown cattail spikes."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(16):
        angle = index * tau / 16 + rng.uniform(-0.20, 0.20)
        offset = rng.uniform(0.01, 0.17)
        lean = rng.uniform(0.08, 0.42)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.035)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.62, 1.10),
                             0.018, 3, rng.uniform(0.30, 0.95), sides=3, thickness=0.40))
    cattails = []
    for index in range(3):
        angle = index * tau / 3 + rng.uniform(-0.35, 0.35)
        offset = rng.uniform(0.02, 0.09)
        lean = rng.uniform(0.04, 0.16)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.035)
        stalk_h = height * rng.uniform(0.88, 1.16)
        stalk = _blade(base, direction, side, stalk_h, 0.010, 3, rng.uniform(0.08, 0.24),
                       sides=4, thickness=1.0)
        blades.append(stalk)
        top = stalk[1]
        cattails.append((tuple(top), (cos(angle) * lean, sin(angle) * lean, 1.0), 0.024, 0.15))
    return blades, cattails


def lilypad(params, seed):
    """Cluster of 4 varied floating notched lily pads (largest bears a water-lily bloom)."""
    rng = _rng(seed)
    radius = params["radius_m"]
    pads = []
    offsets = (
        (0.0, 0.0, 1.05),
        (radius * 1.48, radius * 0.52, 0.80),
        (-radius * 1.18, radius * 0.96, 0.68),
        (-radius * 0.62, -radius * 1.18, 0.54),
    )
    for ox, oy, scale in offsets:
        pads.append((ox + rng.uniform(-0.03, 0.03), oy + rng.uniform(-0.03, 0.03),
                     radius * scale, rng.uniform(0.0, tau)))
    return pads
