"""Lycopodites: low herbaceous lycophyte mat of creeping stems and forking upright shoots.

Interpretation (Lycopodites is a form genus for Lycopodium-like fossil shoots; growth habit
is inferred from living clubmosses): creeping stems radiate over the ground and raise short
upright shoots that fork dichotomously two or three times. Every axis is clothed in small,
spirally set, awl-shaped microphylls, so the shoots read as soft bottle-brushes; some tips
end in a pale sessile strobilus. Herbaceous ground cover under 0.6 m: one canopy primitive,
two LODs.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, direction, horizontal, lerp

SPEC = {
    "wind": "groundcover",
    "atlas_px": 512,
    "lods": 2,
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 490909
SHOOTS = ("shoot_young", "shoot_mature", "shoot_fertile", "shoot_old")
# Age order for picking: fertile tips are a minority of the mature shoots.
BY_AGE = ("shoot_young", "shoot_mature", "shoot_mature", "shoot_fertile", "shoot_old")
PALETTE = {"young": ((0.30, 0.42, 0.17), (0.42, 0.52, 0.22)),
           "mature": ((0.19, 0.31, 0.13), (0.28, 0.40, 0.17)),
           "old": ((0.36, 0.34, 0.16), (0.50, 0.44, 0.21))}
CONE = ((0.55, 0.52, 0.28), (0.66, 0.60, 0.33))


def _leafy(c, rng, pts, angles, radius, colors, splay=(0.35, 0.7)):
    """Clothe an axis in microphylls: a soft dark core, serrated leafy edges and pale tips
    of the leaves facing the viewer, so the axis reads as a bottle-brush."""
    for a, b in zip(pts, pts[1:]):
        c.stroke(a, b, radius * 0.72, radius * 0.66, fr.shade(colors[0], 0.62), relief=0.012, rough=0.68)
    length = sum(((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5 for a, b in zip(pts, pts[1:]))
    count = max(3, int(length / (radius * 0.5)))
    for k in range(count):
        t = min((k + rng.random()) / count, 0.999)
        p, a = cv.along(pts, angles, t)
        nx, ny = -sin(a), cos(a)
        for side in (-1, 1):
            ln = radius * rng.uniform(1.0, 1.5)
            q = (p[0] + nx * side * radius * 0.25, p[1] + ny * side * radius * 0.25)
            c.blade(q, a + side * rng.uniform(*splay), ln, ln * 0.2, fr.lanceolate(0.5), colors[0], colors[1],
                    relief=0.008, rough=0.64, mottling=0.12)
        off = rng.uniform(-0.45, 0.45) * radius
        q = (p[0] + nx * off, p[1] + ny * off)
        c.blade(q, a + rng.uniform(-0.25, 0.25), radius * 0.95, radius * 0.24, fr.lanceolate(0.5), colors[0],
                fr.mix(colors[1], (0.6, 0.62, 0.35), 0.25), relief=0.01, rough=0.62)


def _axis(c, rng, base, angle, length, radius, colors, depth, cone_share, spread=(0.14, 0.3)):
    """One leafy axis forking dichotomously; daughter axes curve back toward the parent's
    heading so the shoot grows as an erect candelabrum."""
    pts, angles = cv.curve(base, angle, length, rng.uniform(-0.12, 0.12) + (pi / 2 - angle) * 0.5, count=7)
    _leafy(c, rng, pts, angles, radius, colors)
    tip, heading = pts[-1], angles[-1]
    if depth > 0:
        fork = rng.uniform(*spread)
        for side in (-1, 1):
            _axis(c, rng, tip, heading + side * fork, length * rng.uniform(0.62, 0.8), radius * 0.86, colors,
                  depth - 1, cone_share, spread)
    elif rng.random() < cone_share:
        c.blade(tip, heading, length * 0.6, radius * 1.05, fr.linear(0.25, 0.9), CONE[0], CONE[1], relief=0.014,
                rough=0.7, veins=_sporophylls, mottling=0.1)


def _sporophylls(x, y):
    """Overlapping sporophyll rows of the strobilus."""
    return np.abs(np.sin((x * 9.0 + np.abs(y) * 0.6) * pi)) ** 6


def _shoot(c, rng, tile, colors, cone_share):
    bx, by = tile.base
    _axis(c, rng, (bx, by + 0.002), pi / 2 + rng.uniform(-0.05, 0.05), tile.length * 0.42, tile.width * 0.062,
          colors, 2, cone_share)


def _creeper(c, rng, tile, colors):
    """Top view of a creeping stem: leaves splayed all round, short upright shoots on
    alternate sides seen from above as leafy knots."""
    bx, by = tile.base
    pts, angles = cv.curve((bx, by + 0.003), pi / 2, tile.length * 0.97, rng.uniform(-0.1, 0.1), count=14)
    _leafy(c, rng, pts, angles, tile.width * 0.11, colors, splay=(0.6, 1.1))
    for k in range(6):
        p, a = cv.along(pts, angles, 0.1 + 0.15 * k)
        side = 1 if k % 2 else -1
        sub, sub_a = cv.curve(p, a + side * rng.uniform(0.6, 0.9), tile.width * 0.36, side * -0.4, count=4)
        _leafy(c, rng, sub, sub_a, tile.width * 0.085, colors, splay=(0.5, 1.0))


def _mat(c, rng, tile):
    """Top view of a patch (far LOD): upright shoots seen from above as leafy rosettes."""
    u0, v0, u1, v1 = tile.box
    span = u1 - u0
    for k in range(44):
        r = span * 0.44 * (rng.random() ** 0.6)
        a = rng.uniform(0, tau)
        centre = ((u0 + u1) * 0.5 + cos(a) * r, (v0 + v1) * 0.5 + sin(a) * r)
        colors = (PALETTE["mature" if k % 3 else "young"] if k % 7 else PALETTE["old"])
        for j in range(5):
            pts, angles = cv.curve(centre, tau * j / 5 + rng.uniform(-0.3, 0.3), span * 0.045, rng.uniform(-0.5, 0.5),
                                   count=3)
            _leafy(c, rng, pts, angles, span * 0.012, colors, splay=(0.5, 1.0))


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(SHOOTS):
        tile = atlas.tile(name, 0.25 * k, 0.5, 0.25 * (k + 1), 1.0)
        colors = PALETTE["young" if k == 0 else "old" if k == 3 else "mature"]
        with c.clipped(tile.box):
            _shoot(c, rng, tile, colors, 0.85 if name == "shoot_fertile" else 0.12)
    for k, name in enumerate(("creeper_a", "creeper_b")):
        tile = atlas.tile(name, 0.125 * k, 0.0, 0.125 * (k + 1), 0.5)
        with c.clipped(tile.box):
            _creeper(c, rng, tile, PALETTE["mature" if k else "young"])
    tile = atlas.tile("mat", 0.25, 0.0, 0.75, 0.5)
    with c.clipped(tile.box):
        _mat(c, rng, tile)
    tile = atlas.tile("tuft", 0.75, 0.0, 1.0, 0.5)
    with c.clipped(tile.box):
        bx, by = tile.base
        for k in range(3):
            _axis(c, rng, (bx + (k - 1) * tile.width * 0.22, by + 0.002), pi / 2 - (k - 1) * 0.35,
                  tile.length * 0.36, tile.width * 0.05, PALETTE["mature" if k != 1 else "young"], 2, 0.2)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=80.0), atlas


class Plant:
    """A mat: creeping stems as ground cards, upright forking shoots as crossed cards."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        density = shape["density"]
        self.radius = (0.25 + 1.5 * h) * w
        self.creepers = []
        az = rng.uniform(0, tau)
        for k in range(5 + int(4 * density)):
            az += tau / (5 + int(4 * density)) + rng.uniform(-0.3, 0.3)
            self.creepers.append({"az": az, "start": rng.uniform(0.0, 0.25) * self.radius,
                                  "length": self.radius * rng.uniform(0.55, 0.95), "curl": rng.uniform(-0.5, 0.5),
                                  "tile": "creeper_a" if k % 2 else "creeper_b"})
        self.shoots = []
        for k in range(int(84 * density * w)):
            creeper = self.creepers[k % len(self.creepers)]
            t = rng.uniform(0.05, 1.0)
            pos = self._along(creeper, t) + horizontal(rng.uniform(0, tau)) * rng.uniform(0.0, 0.05)
            tile = age_tile(rng, shape["leaf_age"], BY_AGE)
            tall = h * rng.uniform(0.5, 1.0) * lerp(1.0, 0.7, t)
            self.shoots.append({"pos": pos, "tall": tall, "spin": rng.uniform(0, tau), "tile": tile,
                                "lean": rng.uniform(0.0, 0.25 * shape["curvature"] + 0.05), "lean_az": rng.uniform(0, tau)})
        self.trunk = (0.0, 0.0)

    @staticmethod
    def _along(creeper, t):
        r = creeper["start"] + creeper["length"] * t
        return horizontal(creeper["az"] + creeper["curl"] * t) * r + Vector((0, 0, 0.004))

    def mesh(self, lod):
        canopy = PlantMesh()
        for creeper in self.creepers:
            tile = self.atlas.tiles[creeper["tile"]]
            a, b = self._along(creeper, 0.0), self._along(creeper, 1.0)
            d = (b - a).normalized()
            length = (b - a).length
            # A leafy creeping stem is a few centimetres wide whatever its length.
            half = min(length * tile.aspect, 0.035 + 0.05 * self.height)
            canopy.card(a, d, d.cross(UP), length, half, tile, bend=(0.0, 0.0),
                        flutter=(0.2, 0.6), rows=2 if lod == 0 else 1, thick=0.002, face=UP, cup=0.15)
        keep = (1.0, 0.75)[lod]
        for i, shoot in enumerate(self.shoots):
            if int((i + 1) * keep) == int(i * keep):
                continue
            tile = self.atlas.tiles[shoot["tile"] if lod == 0 else ("tuft" if i % 3 == 0 else shoot["tile"])]
            up = (UP + horizontal(shoot["lean_az"]) * shoot["lean"]).normalized()
            size = shoot["tall"] * (1.0 if lod == 0 else 1.15)
            for k in range(2 if lod == 0 else 1):
                side = horizontal(shoot["spin"] + k * pi / 2)
                canopy.card(shoot["pos"] - UP * 0.01, up, side, size, size * tile.aspect, tile, bend=(0.0, 1.0),
                            flutter=(0.0, 0.8), rows=2, thick=0.0015, face=side.cross(UP),
                            outward=shoot["pos"] - UP * 0.25, soft=0.55)
        # Two top-view mat cards carpet the patch when seen from above (the game camera).
        tile = self.atlas.tiles["mat"]
        size = self.radius * 1.2
        for k in range(2):
            d, s = horizontal(k * 1.3), horizontal(k * 1.3 + pi / 2)
            canopy.card(-d * size * 0.5 + Vector((0, 0, 0.012 + 0.006 * k)), d, s, size, size * tile.aspect, tile,
                        bend=(0.0, 0.0), flutter=(0.3, 0.5), rows=1, thick=0.002, face=UP)
        return None, canopy
