"""The published canonical a module is fitted to: its surface, its scalp, its rest bones and its beard area.

Modules are built in the survivor's reference space (`space.Lod`: +Z up, front -Y, `z_ref`) and exported
in the canonical's mesh space, so they share its rest pose and inverse binds joint for joint.
"""

from math import atan2, cos, pi, sin
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from generators import identity_family
from generators.humanoid.skeleton import bones as reference_bones
from generators.humanoid.survivor import hair as survivor_hair

from .. import mask as tint_mask, space

CANONICAL = Path(__file__).resolve().parents[5] / "assets/characters" / identity_family.FAMILY_ID
# Rays toward the scalp start from this point inside the skull.
SKULL_CENTRE = Vector((0.0, 0.016, 1.655))
# Hair clears the ear opening of the scalp layer (`mask.scalp_at`) by this much.
EAR_CLEARANCE_M = 0.004


def _ear_top(angle):
    """Top of the scalp's ear opening at head angle `angle` (or 0 away from the ear)."""
    reach = (abs(angle) - tint_mask.EAR_THETA) / (tint_mask.EAR_RADII[0] * 1.3)
    if abs(reach) >= 1:
        return 0.0
    return tint_mask.EAR_Z + tint_mask.EAR_RADII[1] * 1.3 * (1 - reach * reach) ** 0.5 + EAR_CLEARANCE_M


class Canonical:
    def __init__(self, lod=0, path=None):
        self.lod = space.Lod(path or CANONICAL / f"lod{lod}.glb")
        self.tree = BVHTree.FromPolygons([Vector(p) for p in self.lod.points], self.lod.triangles.tolist())
        self.ground = self.lod.ground
        self.bones = {name: (head - Vector((0, 0, self.ground)), tail - Vector((0, 0, self.ground)))
                      for name, (head, tail) in reference_bones().items()}

    def hairline(self, angle, clear_ears=True):
        edge = float(survivor_hair.hairline(angle, 0, 0.0))
        return max(edge, _ear_top(angle)) if clear_ears else edge

    def cast(self, direction):
        """(surface point, outward normal) where a ray from outside toward the skull centre meets the body."""
        direction = Vector(direction).normalized()
        hit, normal, _, _ = self.tree.ray_cast(SKULL_CENTRE + direction * 0.30, -direction, 0.30)
        if hit is None:
            return SKULL_CENTRE + direction * 0.085, direction
        return hit, (normal if normal.dot(direction) > 0 else -normal)

    def scalp(self, angle, t, offset=0.0, clear_ears=True):
        """(point `offset` off the scalp, normal) at head angle `angle`, `t` from the hairline (0) to the
        top of the head (1), on rays from the skull centre."""
        bottom = self.hairline(angle, clear_ears)
        edge, _ = self.cast((sin(angle), -cos(angle), 0.0))
        # Elevation of the hairline point seen from the skull centre, then up to the vertical.
        radial = Vector((edge.x - SKULL_CENTRE.x, edge.y - SKULL_CENTRE.y, 0.0)).length
        low = atan2(bottom - SKULL_CENTRE.z, max(radial, 0.03))
        elevation = low + (pi / 2 - low) * t
        direction = (sin(angle) * cos(elevation), -cos(angle) * cos(elevation), sin(elevation))
        hit, normal = self.cast(direction)
        return hit + normal * offset, normal

    def clear(self, point, margin):
        """Push a point out of the canonical body until it keeps `margin` from the surface."""
        location, normal, _, distance = self.tree.find_nearest(Vector(point))
        if location is None:
            return Vector(point)
        outside = (Vector(point) - location).dot(normal) >= 0
        if outside and distance >= margin:
            return Vector(point)
        return location + normal.normalized() * margin

    def drape(self, start, heading, length, margin, step=0.012):
        """A hanging path from `start`: it bends from `heading` toward gravity and slides off the body."""
        points = [Vector(start)]
        direction = Vector(heading).normalized()
        down = Vector((0.0, 0.0, -1.0))
        travelled = 0.0
        while travelled < length:
            direction = (direction + down * 0.45).normalized()
            point = self.clear(points[-1] + direction * step, margin)
            moved = point - points[-1]
            if moved.length < 1e-6:
                break
            direction = moved.normalized()
            travelled += moved.length
            points.append(point)
        return points


def resample(points, count):
    """`count` points evenly spaced by arc length along a polyline."""
    points = np.array([tuple(p) for p in points])
    lengths = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))))
    targets = np.linspace(0.0, lengths[-1], count)
    return [Vector([float(np.interp(s, lengths, points[:, k])) for k in range(3)]) for s in targets]
