"""Nilssonia: cycadophyte understory with long, irregularly segmented leaves on a short stem.

Interpretation (foliage genus; placed in Cycadales or Nilssoniales, affinity debated): a
squat, armoured stem of persistent leaf bases crowned by a rosette of long strap leaves.
The lamina sits on the upper side of a stout rachis and is cut into irregular parallel-
veined segments of varying width (some leaves almost entire). Leaves flush in whorls:
upright pale young leaves inside, arching mature leaves, drooping old leaves outside.
Some seeds grow a low branched stem with two or three crowns, a nod to Nilssoniocladus
short shoots bearing Nilssonia leaf clusters.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .barks import leaf_base_armor
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, safe_droop

SPEC = {
    "wind": "cycad",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 430303
LEAVES = ("leaf_young", "leaf_mature", "leaf_mature2", "leaf_old")
PALETTE = {"young": ((0.36, 0.46, 0.22), (0.47, 0.56, 0.28)),
           "mature": ((0.18, 0.28, 0.14), (0.27, 0.37, 0.18)),
           "old": ((0.33, 0.33, 0.16), (0.50, 0.42, 0.20))}


def _leaf(c, rng, tile, palette, gaps, wither=0.0):
    """Stout rachis with a lamina cut into irregular, parallel-veined segments."""
    bx, by = tile.base
    length = tile.length * 0.97
    half = tile.width * 0.44
    bend = rng.uniform(-0.05, 0.05)
    pts, angles = fr.cv.curve((bx, by + 0.003), pi / 2, length, bend, count=24)
    t = 0.05
    profile = fr.linear(tip=0.16, base=0.35)
    while t < 0.975:
        seg = (rng.uniform(0.05, 0.11) if rng.random() < 0.18 else rng.uniform(0.012, 0.045)) * (0.6 if gaps < 0.3 else 1.0)
        mid = min(t + seg * 0.5, 0.985)
        p, a = fr.cv.along(pts, angles, mid)
        reach = half * float(profile(np.array([mid]))[0]) * rng.uniform(0.92, 1.0)
        col0, col1 = palette
        if wither and mid > 1.0 - wither:
            col1 = fr.mix(col1, (0.45, 0.34, 0.18), 0.8)
            col0 = fr.mix(col0, (0.40, 0.33, 0.18), 0.5)
        width = seg * length * 0.5 * (1.0 - gaps * rng.uniform(0.05, 0.35))
        for side in (-1, 1):
            ang = a + side * (pi / 2 - rng.uniform(0.12, 0.3))
            c.blade(p, ang, max(reach, 0.002), max(width, 0.0015), fr.rounded(0.95), col0, col1,
                    veins=fr.parallel_veins(max(3, int(width * 1024 / 2.4))), relief=0.01, rough=0.56, fold=0.08,
                    edge=0.25, mottling=0.08)
        t += seg
    for i, (p0, p1) in enumerate(zip(pts, pts[1:])):
        f = i / len(pts)
        c.stroke(p0, p1, tile.width * 0.035 * (1 - 0.7 * f), tile.width * 0.035 * (1 - 0.7 * (f + 1 / len(pts))),
                 fr.shade(palette[0], 0.85), relief=0.02, rough=0.5)


def _cataphylls(c, rng, tile):
    bx, by = tile.base
    for k in range(9):
        f = k / 8 - 0.5
        c.blade((bx + f * tile.width * 0.5, by + 0.004), pi / 2 - f * 0.9, tile.length * rng.uniform(0.6, 0.95),
                tile.width * 0.09, fr.lanceolate(0.5), (0.30, 0.22, 0.14), (0.46, 0.36, 0.22), relief=0.012,
                rough=0.8, veins=fr.parallel_veins(6), mottling=0.2)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    specs = (("leaf_young", PALETTE["young"], 0.1, 0.0), ("leaf_mature", PALETTE["mature"], 0.8, 0.0),
             ("leaf_mature2", PALETTE["mature"], 0.25, 0.05), ("leaf_old", PALETTE["old"], 0.9, 0.35))
    for k, (name, palette, gaps, wither) in enumerate(specs):
        tile = atlas.tile(name, 0.2 * k, 0.0, 0.2 * (k + 1), 1.0)
        with c.clipped(tile.box):
            _leaf(c, rng, tile, palette, gaps, wither)
    tile = atlas.tile("leaf_short", 0.8, 0.35, 1.0, 1.0)
    with c.clipped(tile.box):
        _leaf(c, rng, tile, PALETTE["young"], 0.4)
    tile = atlas.tile("cataphyll", 0.8, 0.0, 1.0, 0.33)
    with c.clipped(tile.box):
        _cataphylls(c, rng, tile)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


def paint_bark(shape, size=512):
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    return leaf_base_armor(FAMILY_SEED + 5, size, (0.34, 0.27, 0.19), (0.52, 0.46, 0.34), rows=6, tint=tint)


class Plant:
    """Squat armoured stem (or a low branched stem) with whorled leaf flushes per crown."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.stem_h = h * rng.uniform(0.18, 0.3)
        self.stem_r = max(0.08, h * 0.075 * (0.8 + 0.3 * w))
        crowns = 1 + (seed % 3 == 0) + (seed % 9 == 0)
        self.crowns = []
        for k in range(crowns):
            if k == 0:
                base, heading = Vector((0, 0, -0.18)), UP.copy()
                height = self.stem_h
            else:
                az = rng.uniform(0, tau)
                base = Vector((0, 0, self.stem_h * 0.35))
                heading = direction(az, rng.uniform(0.75, 1.0))
                height = self.stem_h * rng.uniform(0.6, 0.85)
            pts = arc(base, heading, height + (0.18 if k == 0 else 0.0), lift=0.2 if k else 0.0, count=5, rng=rng)
            self.crowns.append({"pts": pts, "radius": self.stem_r * (1.0 if k == 0 else 0.7),
                                "leaves": self._leaves(rng, pts[-1], 1.0 if k == 0 else 0.7)})
        self.trunk = (self.stem_r, self.stem_h)

    def _leaves(self, rng, top, scale):
        h, curv = self.height, self.shape["curvature"]
        count = int(22 * (0.75 + 0.45 * self.shape["density"]) * scale)
        leaves = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.2, 0.2)
            flush = i / count
            elev = lerp(0.12, 1.25, flush ** 1.1) + rng.uniform(-0.1, 0.1)
            reach = (h - self.stem_h) * scale * lerp(1.15, 0.85, flush) * rng.uniform(0.9, 1.08)
            leaves.append({"az": az, "elev": elev, "length": reach, "flush": flush,
                           "droop": (0.9 - 0.75 * flush) * (0.6 + 0.8 * curv), "roll": rng.uniform(-0.25, 0.25),
                           "tile": "leaf_old" if flush < 0.18 else
                           ("leaf_short" if flush > 0.9 else age_tile(rng, self.shape["leaf_age"], LEAVES[:3]))})
        return leaves

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides, rows = (12, 8, 6)[lod], (5, 3, 2)[lod]
        keep = (1.0, 0.72, 0.45)[lod]
        for crown in self.crowns:
            pts, r = crown["pts"], crown["radius"]
            n = len(pts)
            radii = [r * (1.12 - 0.25 * i / (n - 1)) for i in range(n)]
            radii[0] *= 1.1
            wood.tube(pts, radii, [0.0] * (n - 1) + [0.05], sides, tile_len=r * 4.0, segments=(4, 3, 2)[lod],
                      profile=lambda t, a: 1.0 + 0.05 * cos(a * 6.0 + t * 9.0))
            top = pts[-1]
            for i, leaf in enumerate(crown["leaves"]):
                if int((i + 1) * keep) == int(i * keep):
                    continue
                self._leaf(canopy, leaf, top, r, rows, lod)
            if lod < 2:
                tile = self.atlas.tiles["cataphyll"]
                for k in range(6 if lod == 0 else 3):
                    az = tau * k / (6 if lod == 0 else 3)
                    d = (horizontal(az) * 0.35 + UP).normalized()
                    size = r * 1.2
                    canopy.card(top + horizontal(az) * r * 0.3 - UP * 0.05, d, horizontal(az + pi / 2), size,
                                size * tile.aspect, tile, bend=(0.05, 0.15), flutter=(0.0, 0.3), rows=1, thick=0.003,
                                face=horizontal(az))
        return wood, canopy

    def _leaf(self, canopy, leaf, top, stem_r, rows, lod):
        tile = self.atlas.tiles[leaf["tile"]]
        d = direction(leaf["az"], leaf["elev"])
        origin = top + horizontal(leaf["az"]) * stem_r * 0.55 - UP * 0.03 * (1 - leaf["flush"])
        length = leaf["length"]
        half = length * tile.aspect * (1.25 if lod == 2 else 1.0)
        side = horizontal(leaf["az"] + pi / 2)
        droop = safe_droop(origin.z, leaf["elev"], length, leaf["droop"] + 0.25)
        canopy.card(origin, d, side, length, half, tile, bend=(0.05, 1.0), flutter=(0.0, 1.0),
                    droop=droop, cup=-0.35, twist=leaf["roll"], outward=top - UP * 0.4, soft=0.3,
                    rows=rows, thick=0.004, face=UP)
