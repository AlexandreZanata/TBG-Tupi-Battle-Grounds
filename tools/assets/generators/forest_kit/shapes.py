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
    rng = _rng(seed)
    size = params["size_m"]
    prims = []
    for index in range(4):
        radii = tuple(rng.uniform(0.38, 0.62) * size * f for f in (1.0, 0.85, 0.55))
        angle = rng.uniform(0, tau)
        offset = rng.uniform(0.0, 0.28) * size
        prims.append(Prim("ellipsoid", (offset * cos(angle), offset * sin(angle), radii[2] * 0.55),
                          radii=radii, axis=(cos(angle + 1.2), sin(angle + 1.2), 0.0), k=0.12 * size))
    for index in range(5):
        angle = rng.uniform(0, tau)
        slope = rng.uniform(0.35, 0.95)
        normal = (cos(angle) * slope, sin(angle) * slope, (1 - slope * slope) ** 0.5)
        distance = rng.uniform(0.30, 0.42) * size
        prims.append(Prim("plane", tuple(n * distance for n in normal), axis=normal, k=0.05 * size,
                          subtract=True))
    prims.append(Prim("plane", (0.0, 0.0, -0.08 * size), axis=(0.0, 0.0, -1.0), k=0.02 * size, subtract=True))
    return prims, {}


def log(params, seed):
    rng = _rng(seed)
    length = params["length_m"]
    radius = 0.26 * length / 3.2
    half = length / 2
    prims = [Prim("cone", (-half, 0.0, radius * 0.75), (half, 0.0, radius * 0.62), radius, radius * 0.82,
                  k=0.03, tags={"bark": True})]
    for index in range(2):
        x = rng.uniform(-0.5, 0.6) * half
        angle = rng.uniform(0.6, 2.4)
        tip = (x + 0.2, 0.42 * cos(angle) * length / 3.2, radius + 0.42 * sin(angle) * length / 3.2)
        prims.append(Prim("cone", (x, 0.0, radius * 0.75), tip, radius * 0.32, radius * 0.18, k=0.05,
                          tags={"bark": True}))
    for sign in (1, -1):
        normal = (sign, 0.0, rng.uniform(-0.25, 0.25))
        prims.append(Prim("plane", (sign * (half - 0.05), 0.0, 0.0), axis=normal, k=0.01, subtract=True))
    prims.append(Prim("plane", (0.0, 0.0, -0.02), axis=(0.0, 0.0, -1.0), k=0.02, subtract=True))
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
    """Lush 14-blade 2-segment arching meadow grass clump (closed shells)."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(14):
        angle = index * tau / 14 + rng.uniform(-0.22, 0.22)
        offset = rng.uniform(0.01, 0.14)
        lean = rng.uniform(0.22, 0.68)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.025)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.62, 1.08),
                             rng.uniform(0.018, 0.026), 2, rng.uniform(0.45, 1.05),
                             sides=3, thickness=0.45))
    return blades


def flower(params, seed):
    """Compact grass tuft topped with 5 tiny meadow wildflowers (white & buttercup)."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(8):
        angle = index * tau / 8 + rng.uniform(-0.25, 0.25)
        offset = rng.uniform(0.01, 0.10)
        lean = rng.uniform(0.28, 0.65)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.02)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.55, 0.85),
                             0.018, 2, rng.uniform(0.5, 0.95), sides=3, thickness=0.45))
    blossoms = []
    for index in range(5):
        angle = index * tau / 5 + rng.uniform(-0.35, 0.35)
        offset = rng.uniform(0.02, 0.11)
        lean = rng.uniform(0.18, 0.45)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.02)
        stem = _blade(base, direction, side, height * rng.uniform(0.75, 1.12),
                      0.010, 2, rng.uniform(0.25, 0.55), sides=3, thickness=0.8)
        blades.append(stem)
        tip = stem[1]
        blossoms.append((tuple(tip), rng.uniform(0.022, 0.032), index % 2 == 0))
    return blades, blossoms


def reed(params, seed):
    """Shoreline pond reeds: tall slender sedge blades + 2 dark-brown cattail spikes."""
    rng = _rng(seed)
    height = params["height_m"]
    blades = []
    for index in range(11):
        angle = index * tau / 11 + rng.uniform(-0.2, 0.2)
        offset = rng.uniform(0.01, 0.12)
        lean = rng.uniform(0.08, 0.38)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.03)
        blades.append(_blade(base, direction, side, height * rng.uniform(0.65, 1.05),
                             0.020, 2, rng.uniform(0.25, 0.85), sides=3, thickness=0.45))
    cattails = []
    for index in range(2):
        angle = rng.uniform(0, tau)
        offset = rng.uniform(0.02, 0.06)
        lean = rng.uniform(0.04, 0.14)
        direction = (cos(angle) * lean, sin(angle) * lean, 1.0)
        side = (-sin(angle), cos(angle), 0.0)
        base = (offset * cos(angle), offset * sin(angle), -0.03)
        stalk_h = height * rng.uniform(0.92, 1.15)
        stalk = _blade(base, direction, side, stalk_h, 0.011, 2, rng.uniform(0.08, 0.22),
                       sides=4, thickness=1.0)
        blades.append(stalk)
        top = stalk[1]
        cattails.append((tuple(top), (cos(angle) * lean, sin(angle) * lean, 1.0), 0.024, 0.14))
    return blades, cattails


def lilypad(params, seed):
    """Cluster of 3 floating notched lily pads (closed beveled thin discs)."""
    rng = _rng(seed)
    radius = params["radius_m"]
    pads = []
    offsets = ((0.0, 0.0, 1.0), (radius * 1.45, radius * 0.55, 0.78), (-radius * 1.15, radius * 0.95, 0.66))
    for ox, oy, scale in offsets:
        pads.append((ox + rng.uniform(-0.03, 0.03), oy + rng.uniform(-0.03, 0.03),
                     radius * scale, rng.uniform(0.0, tau)))
    return pads
