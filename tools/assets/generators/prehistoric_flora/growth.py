"""Small shared growth helpers: curved axes, wind ramps, crown normals and age sampling."""

from math import cos, pi, sin

from mathutils import Vector

UP = Vector((0.0, 0.0, 1.0))


def smoothstep(edge0, edge1, x):
    t = min(max((x - edge0) / max(edge1 - edge0, 1e-9), 0.0), 1.0)
    return t * t * (3.0 - 2.0 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def horizontal(azimuth):
    return Vector((cos(azimuth), sin(azimuth), 0.0))


def direction(azimuth, elevation):
    """Unit vector from an azimuth and an elevation above the horizon (radians)."""
    return Vector((cos(azimuth) * cos(elevation), sin(azimuth) * cos(elevation), sin(elevation)))


def arc(start, heading, length, gravity=0.0, lift=0.0, count=8, wobble=0.0, rng=None):
    """Dense points of a growing axis: starts along `heading`, bends down by `gravity`
    radians (or up by `lift`) over its length and wanders by `wobble` metres."""
    pts = [Vector(start)]
    d = Vector(heading).normalized()
    step = length / count
    side = d.cross(UP)
    side = side.normalized() if side.length > 1e-4 else Vector((1.0, 0.0, 0.0))
    phase = rng.uniform(0.0, 6.283) if rng else 0.0
    for i in range(count):
        t = (i + 0.5) / count
        turn = (gravity - lift) / count
        axis = d.cross(-UP)
        if axis.length > 1e-4:
            d = (d * cos(turn) + axis.normalized().cross(d) * sin(turn)).normalized()
        p = pts[-1] + d * step
        if wobble:
            p = p + side * (sin(phase + t * pi * 2.2) * wobble / count)
        pts.append(p)
    return pts


def resample(pts, t):
    """Point at fraction `t` of the polyline length."""
    total = sum((b - a).length for a, b in zip(pts, pts[1:]))
    target, walked = total * min(max(t, 0.0), 1.0), 0.0
    for a, b in zip(pts, pts[1:]):
        seg = (b - a).length
        if walked + seg >= target and seg > 0:
            return a.lerp(b, (target - walked) / seg)
        walked += seg
    return pts[-1].copy()


def tangent(pts, t):
    a, b = resample(pts, max(0.0, t - 0.02)), resample(pts, min(1.0, t + 0.02))
    d = b - a
    return d.normalized() if d.length > 1e-6 else UP.copy()


def ramp(values, count):
    """`count` evenly spaced samples of a piecewise-linear ramp given as [(t, value), ...]."""
    out = []
    for i in range(count):
        t = i / max(count - 1, 1)
        for (t0, a), (t1, b) in zip(values, values[1:]):
            if t <= t1 or (t1, b) == values[-1]:
                out.append(lerp(a, b, min(max((t - t0) / max(t1 - t0, 1e-9), 0.0), 1.0)))
                break
    return out


def age_tile(rng, mean, names):
    """Pick a leaf tile by age: names ordered young -> old, `mean` in [0, 1]."""
    age = min(max(rng.gauss(mean, 0.22), 0.0), 0.999)
    return names[int(age * len(names))]


def safe_droop(z0, elevation, length, droop, floor=0.04, rows=8):
    """Largest droop (<= `droop`) whose leaf spine stays above `floor` metres."""
    while droop > 0.0:
        z, lowest = z0, z0
        for j in range(rows):
            z += length / rows * sin(elevation - droop * (j + 0.5) / rows)
            lowest = min(lowest, z)
        if lowest >= floor:
            return droop
        droop -= 0.05
    return 0.0
