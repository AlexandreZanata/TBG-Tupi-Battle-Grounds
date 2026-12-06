"""Body paths and profiles: limb polylines from the canonical's joints, sub-paths by arc length, and
piecewise-linear ease profiles."""

import numpy as np
from mathutils import Vector

from ..shapes import arc


def ramp(*keys):
    """f(x) interpolating (x, value) keys linearly, held flat past the ends."""
    xs = np.array([k[0] for k in keys], dtype=float)
    ys = np.array([k[1] for k in keys], dtype=float)
    order = np.argsort(xs)
    xs, ys = xs[order], ys[order]
    return lambda x: np.interp(x, xs, ys)


def sub(points, start, end):
    """The polyline from arc length `start` to `end` (metres); a negative start extends the first segment
    backwards, an end past the last point extends the last segment."""
    points = [Vector(p) for p in points]
    first = (points[1] - points[0]).normalized()
    last = (points[-1] - points[-2]).normalized()
    lengths = arc(points)
    out = []
    if start < 0:
        out.append(points[0] + first * start)
    else:
        out.append(_at(points, lengths, start))
    for point, length in zip(points, lengths):
        if max(start, 0) < length < end:
            out.append(point)
    out.append(points[-1] + last * (end - lengths[-1]) if end > lengths[-1] else _at(points, lengths, end))
    return out


def _at(points, lengths, distance):
    k = int(np.clip(np.searchsorted(lengths, distance) - 1, 0, len(points) - 2))
    span = max(lengths[k + 1] - lengths[k], 1e-9)
    t = (distance - lengths[k]) / span
    return points[k] * (1 - t) + points[k + 1] * t


def arm(body, side):
    """Shoulder, elbow, wrist and knuckle of one arm."""
    hand_tail = body.ctx.bones[f"hand_{side}"][1] + Vector((0, 0, body.ground))
    return [body.joint(f"upperarm_{side}"), body.joint(f"forearm_{side}"), body.joint(f"hand_{side}"), hand_tail]


def leg(body, side):
    """Hip, knee and ankle of one leg."""
    return [body.joint(f"thigh_{side}"), body.joint(f"shin_{side}"), body.joint(f"foot_{side}")]


def side_sign(side):
    return 1.0 if side == "l" else -1.0
