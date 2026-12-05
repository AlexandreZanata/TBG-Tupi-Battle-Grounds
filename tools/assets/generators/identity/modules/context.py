"""The published canonical a module is fitted to: its surface, its scalp, its rest bones and its beard area.

Modules are built in the survivor's reference space (`space.Lod`: +Z up, front -Y, `z_ref`) and exported
in the canonical's mesh space, so they share its rest pose and inverse binds joint for joint.
"""

from math import cos, pi, sin
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

from generators import identity_family
from generators.humanoid.skeleton import bones as reference_bones

from .. import hairline as identity_hairline, space

CANONICAL = Path(__file__).resolve().parents[5] / "assets/characters" / identity_family.FAMILY_ID
# Rays toward the scalp start from this point inside the skull.
SKULL_CENTRE = Vector((0.0, 0.016, 1.655))
# Joints a module part lying on the scalp may follow, as the skin under it does.
SCALP_JOINTS = ("head", "neck", "spine_03")
# Elevations (radians from the skull centre) searched for the ray that meets the hairline.
ELEVATIONS = (-1.35, 1.0)


class Canonical:
    def __init__(self, lod=0, path=None):
        self.lod = space.Lod(path or CANONICAL / f"lod{lod}.glb")
        self.tree = BVHTree.FromPolygons([Vector(p) for p in self.lod.points], self.lod.triangles.tolist())
        self.ground = self.lod.ground
        self.bones = {name: (head - Vector((0, 0, self.ground)), tail - Vector((0, 0, self.ground)))
                      for name, (head, tail) in reference_bones().items()}
        self.nearest = KDTree(len(self.lod.points))
        for index, point in enumerate(self.lod.points):
            self.nearest.insert(Vector(point), index)
        self.nearest.balance()
        self._lows = {}

    def hairline(self, angle, clear_ears=True):
        return float(identity_hairline.edge(angle, clear_ears))

    def skin_at(self, point):
        """The scalp's own skin under `point`, kept to the head, neck and upper back joints, so hair lying on
        the nape bends with the skin instead of riding the head alone."""
        _, index, _ = self.nearest.find(Vector(point))
        kept = [(name, weight) for name, weight in self.lod.influences[index] if name in SCALP_JOINTS]
        total = sum(weight for _, weight in kept)
        return [(name, weight / total) for name, weight in kept] if total > 0 else [("head", 1.0)]

    def _low(self, angle, bottom):
        """Elevation from the skull centre of the ray that meets the scalp at height `bottom` (bisection: the
        nape and the temples curve in, so a sphere's elevation lands the edge too high)."""
        key = (round(angle, 6), round(bottom, 6))
        if key not in self._lows:
            low, high = ELEVATIONS
            for _ in range(18):
                middle = (low + high) / 2
                hit, _ = self.cast((sin(angle) * cos(middle), -cos(angle) * cos(middle), sin(middle)))
                low, high = (middle, high) if hit.z < bottom else (low, middle)
            self._lows[key] = (low + high) / 2
        return self._lows[key]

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
        low = self._low(angle, self.hairline(angle, clear_ears))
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

    def lean(self, point, margin, rate):
        """Move a point a share `rate` of the way back to `margin` off the body: hair resting on it."""
        location, normal, _, distance = self.tree.find_nearest(Vector(point))
        if location is None or distance <= margin or (Vector(point) - location).dot(normal) < 0:
            return Vector(point)
        return Vector(point).lerp(location + normal.normalized() * margin, rate)

    def _on_back(self, point, margin, hug):
        """Slide `point` straight back (+y) until it keeps `margin` off the body, or forward a share `hug` of
        its gap beyond `margin`: it never moves sideways or up, so a tail keeps falling down the back."""
        point = Vector(point)
        for _ in range(8):
            location, normal, _, distance = self.tree.find_nearest(point)
            if location is None:
                break
            gap = distance if (point - location).dot(normal) >= 0 else -distance
            if gap >= margin:
                point.y -= (gap - margin) * hug
                break
            point.y += (margin - gap) * 1.2
        return point

    def drape(self, start, heading, length, margin, step=0.012, hug=0.0, spine=False):
        """A hanging path from `start`: it bends from `heading` toward gravity and slides off the body; with
        `hug`, it also settles back onto the body, as a tied tail lies on the nape instead of hanging in air.
        With `spine`, it keeps to the start's side-to-side place and only ever falls: a tail down the back's
        middle rides over the nape's and shoulder blades' ridges instead of sliding off them to one side."""
        points = [Vector(start)]
        direction = Vector(heading).normalized()
        down = Vector((0.0, 0.0, -1.0))
        travelled = 0.0
        while travelled < length:
            direction = (direction + down * 0.45).normalized()
            if spine:
                point = self._on_back(points[-1] + direction * step, margin, hug)
            else:
                point = self.clear(points[-1] + direction * step, margin)
                if hug:
                    point = self.lean(point, margin, hug)
            moved = point - points[-1]
            if moved.length < 1e-6:
                break
            direction = moved.normalized()
            travelled += moved.length
            points.append(point)
        return points


def smooth(points, passes=3):
    """Even out a polyline's kinks (ends fixed): a path pushed out of the body point by point zigzags where
    the nearest surface jumps between neighbouring faces."""
    points = [Vector(p) for p in points]
    for _ in range(passes):
        inner = [(a + b * 2.0 + c) / 4.0 for a, b, c in zip(points, points[1:], points[2:])]
        points = [points[0]] + inner + [points[-1]]
    return points


def resample(points, count):
    """`count` points evenly spaced by arc length along a polyline."""
    points = np.array([tuple(p) for p in points])
    lengths = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))))
    targets = np.linspace(0.0, lengths[-1], count)
    return [Vector([float(np.interp(s, lengths, points[:, k])) for k in range(3)]) for s in targets]
