"""Paths that lie on the body: straps, baldrics and cords drawn through a few control points, projected onto
a body region and lifted by an ease so they ride over the garments beneath them."""

import numpy as np
from mathutils import Vector

from .. import garments
from ..shapes import arc


def resample(controls, samples):
    """`samples` points evenly spaced by arc length along the polyline through `controls`."""
    points = np.array([tuple(p) for p in controls], dtype=float)
    lengths = arc(points)
    at = np.linspace(0.0, lengths[-1], samples)
    return np.stack([np.interp(at, lengths, points[:, k]) for k in range(3)], axis=1)


def follow(body, controls, ease, samples, tree=None, smooth=3, passes=1):
    """(points, outward normals) along `controls`, each projected onto `tree` (default: the whole body) and
    lifted by `ease` (metres, or a function of the fraction along the path). In a concave corner (neck into
    shoulder) one push clear of the nearest surface can land near another, so `passes` repeats it."""
    tree = tree or body.full
    raw = resample(controls, samples)
    lift = ease if callable(ease) else (lambda t, e=ease: e)
    points, normals = [], []
    for k, point in enumerate(raw):
        found = body.nearest(point, tree)
        t = k / max(samples - 1, 1)
        if found is None:
            points.append(Vector(point))
            normals.append(Vector((0, 0, 1)))
            continue
        location, normal, _ = found
        normal = normal.normalized()
        points.append(location + normal * float(lift(t)))
        normals.append(normal)
    for _ in range(passes):
        for _ in range(smooth):
            points = [points[0]] + [(points[i - 1] + points[i] * 2 + points[i + 1]) / 4
                                    for i in range(1, len(points) - 1)] + [points[-1]]
        for k, point in enumerate(points):
            t = k / max(samples - 1, 1)
            for _ in range(passes):
                point = body.clear(point, float(lift(t)) * 0.8, tree)
            points[k] = point
    return points, normals


def ring(body, z, ease, cols, tree, centre=(0.0, 0.0)):
    """A closed horizontal ring around `tree` at height z, lifted by `ease`, and its outward normals."""
    middle, radii = garments.torso_section(body, z, cols, tree, 2, centre[1], centre[0])
    _, dirs = garments.torso_directions(cols)
    points = [Vector(tuple(np.array(middle) + d * (r + ease))) for d, r in zip(dirs, radii)]
    return points, [Vector(tuple(d)) for d in dirs]
