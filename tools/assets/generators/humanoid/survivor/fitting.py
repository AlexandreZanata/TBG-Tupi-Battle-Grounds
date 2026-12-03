"""Fit garment patches to the sculpted body: march the pilot's signed distance field in reference space."""

import numpy as np
from mathutils import Vector

from generators.sculpt import sdf

# The evaluator's background value (`sdf.evaluate`), so marched surfaces match the sculpt exactly.
OUTSIDE = 0.05


class Field:
    """The smooth union of the pilot's masses, evaluated in the order the sculpt merges them."""

    def __init__(self, prims, groups=None):
        self.prims = [prim for prim in prims if groups is None or prim.subtract or prim.group in groups]

    def __call__(self, points):
        points = np.asarray(points, dtype=float).reshape(-1, 3)
        field = np.full(len(points), OUTSIDE)
        for prim in self.prims:
            value = sdf.distance(prim, points)
            field = sdf.smooth_subtract(field, value, prim.k) if prim.subtract else \
                sdf.smooth_union(field, value, prim.k)
        return field

    def exits(self, origins, directions, reach, steps=240):
        """Distance from each inside origin along its direction to the outermost surface crossing."""
        origins = np.asarray(origins, dtype=float).reshape(-1, 3)
        directions = np.asarray(directions, dtype=float).reshape(-1, 3)
        t = np.linspace(0.0, reach, steps)
        samples = origins[:, None, :] + directions[:, None, :] * t[None, :, None]
        values = self(samples.reshape(-1, 3)).reshape(len(origins), steps)
        result = []
        for row in values:
            inside = np.nonzero(row <= 0.0)[0]
            if not len(inside) or inside[-1] == steps - 1:
                result.append(None)
                continue
            i = inside[-1]
            a, b = row[i], row[i + 1]
            result.append(float(t[i] + (t[i + 1] - t[i]) * a / (a - b)))
        return result

    def limb(self, group):
        """The field of one limb group alone, so a march around a forearm never reaches the torso."""
        return Field(self.prims, {group})

    def first_exit(self, origins, directions, reach, steps=240):
        """Distance from each inside origin to the first point where its ray leaves the surface."""
        origins = np.asarray(origins, dtype=float).reshape(-1, 3)
        directions = np.asarray(directions, dtype=float).reshape(-1, 3)
        t = np.linspace(0.0, reach, steps)
        samples = origins[:, None, :] + directions[:, None, :] * t[None, :, None]
        values = self(samples.reshape(-1, 3)).reshape(len(origins), steps)
        result = []
        for row in values:
            outside = np.nonzero(row > 0.0)[0]
            if not len(outside) or outside[0] == 0:
                raise ValueError("a fitted garment edge starts outside the body")
            i = outside[0] - 1
            a, b = row[i], row[i + 1]
            result.append(float(t[i] + (t[i + 1] - t[i]) * a / (a - b)))
        return result

    def first_hit(self, origins, directions, reach, steps=320):
        """Distance from each outside origin to the first surface it meets."""
        origins = np.asarray(origins, dtype=float).reshape(-1, 3)
        directions = np.asarray(directions, dtype=float).reshape(-1, 3)
        t = np.linspace(0.0, reach, steps)
        samples = origins[:, None, :] + directions[:, None, :] * t[None, :, None]
        values = self(samples.reshape(-1, 3)).reshape(len(origins), steps)
        result = []
        for row in values:
            inside = np.nonzero(row <= 0.0)[0]
            if not len(inside) or inside[0] == 0:
                result.append(None)
                continue
            i = inside[0] - 1
            a, b = row[i], row[i + 1]
            result.append(float(t[i] + (t[i + 1] - t[i]) * a / (a - b)))
        return result

    def normal(self, point, step=0.0015):
        point = np.asarray(point, dtype=float)
        offsets = np.eye(3) * step
        values = self(np.concatenate((point + offsets, point - offsets)))
        gradient = values[:3] - values[3:]
        return Vector(gradient / max(np.linalg.norm(gradient), 1e-9))


def loop_tube(p, points, normals, skins, tex, half_width, half_height, sides=5, lift=0.0015):
    """A closed rolled edge along a surface loop: a torus whose section lies across the loop."""
    count = len(points)
    rings = []
    for i in range(count):
        center = points[i] + normals[i] * lift
        tangent = (points[(i + 1) % count] - points[i - 1]).normalized()
        up = (normals[i] - tangent * tangent.dot(normals[i])).normalized()
        across = up.cross(tangent).normalized()
        ring = []
        for j in range(sides):
            angle = 2.0 * np.pi * j / sides
            ring.append(p.point(center + across * (half_width * np.cos(angle)) + up * (half_height * np.sin(angle)),
                                skins[i]))
        rings.append(ring)
    # Sections run along the loop and the last one joins the first, closing the torus.
    p.grid(rings + [rings[0]], tex)
