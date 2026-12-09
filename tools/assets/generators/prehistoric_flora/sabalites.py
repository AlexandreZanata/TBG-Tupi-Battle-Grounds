"""Sabalites: a fan palm of oases, spring lines and riverbanks in dry country (Seamless Frontier).

Interpretation (Sabalites, Arecaceae, a costapalmate fan palm known from the Late
Cretaceous): a single slender, slightly leaning trunk clad above in persistent split leaf
bases ("boots"), smoother and grey toward the flared, root-bound foot. The crown carries a
ball of long-petioled fan leaves, each blade divided into stiff segments whose tips split
and droop; the oldest leaves hang dead in a brown skirt below the crown. `dry` yellows the
crown and lengthens the skirt; `snow`/`char` only tint. Wind class `palm`.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .barks import leaf_base_armor
from .geometry import PlantMesh
from .growth import UP, direction, horizontal, lerp, safe_droop

SPEC = {
    "wind": "palm",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 680808
PALETTE = {"young": ((0.30, 0.40, 0.18), (0.46, 0.54, 0.26)),
           "mature": ((0.17, 0.27, 0.13), (0.30, 0.40, 0.19)),
           "old": ((0.32, 0.34, 0.16), (0.50, 0.46, 0.22)),
           "dead": ((0.36, 0.28, 0.18), (0.56, 0.44, 0.28))}
DRY = {"young": ((0.38, 0.42, 0.22), (0.56, 0.58, 0.32)),
       "mature": ((0.26, 0.32, 0.17), (0.42, 0.46, 0.24)),
       "old": ((0.42, 0.40, 0.20), (0.62, 0.54, 0.28)),
       "dead": ((0.46, 0.36, 0.22), (0.66, 0.54, 0.34))}
LEAVES = ("fan_young", "fan_mature", "fan_old")
PETIOLE = 0.46  # fraction of a leaf card taken by the petiole


def _palette(shape, key):
    return tuple(fr.mix(a, b, shape["dry"]) for a, b in zip(PALETTE[key], DRY[key]))


def _segment_profile(x):
    """A stiff fan segment: narrow at the hastula, broad mid-blade, split and tapered tip."""
    return np.clip(np.minimum(1.0, 0.25 + x / 0.25) * (1.0 - x) ** 0.45, 0.0, 1.0)


def _fan(c, rng, tile, palette, wither=0.0, spread=1.3 * pi):
    u0, v0, u1, v1 = tile.box
    bx, by = tile.base
    w, l = u1 - u0, v1 - v0
    col0, col1 = palette
    hastula = (bx, by + l * PETIOLE)
    c.stroke((bx, by + 0.003), hastula, w * 0.03, w * 0.022, fr.shade(col0, 0.8), relief=0.02, rough=0.5)
    radius = min(w * 0.49, l * (1.0 - PETIOLE) * 0.98)
    segments = 28 if spread > pi else 18
    # The costa runs on into the blade, so the middle segments are the longest (costapalmate).
    for k in range(segments):
        f = (k + 0.5) / segments - 0.5
        a = pi / 2 + f * spread + rng.uniform(-0.02, 0.02)
        ln = radius * (1.0 - 0.32 * abs(f) ** 1.6) * rng.uniform(0.9, 1.0)
        base = (hastula[0] + cos(pi / 2) * 0.0, hastula[1] + l * 0.02 * (0.5 - abs(f)))
        c0, c1 = col0, col1
        if wither and rng.random() < wither:
            c1 = fr.mix(c1, (0.58, 0.46, 0.28), 0.8)
        split = 0.72
        c.blade(base, a, ln * split, ln * 0.06, lambda x: np.clip(np.minimum(1.0, 0.25 + x / 0.3), 0, 1), c0,
                fr.mix(c0, c1, 0.6), veins=fr.parallel_veins(4), relief=0.012, rough=0.55, midrib=ln * 0.006,
                fold=0.35, edge=0.2, mottling=0.06)
        mid = (base[0] + cos(a) * ln * split, base[1] + sin(a) * ln * split)
        for side in (-1, 1):
            c.blade(mid, a + side * 0.06 + f * 0.25, ln * (1 - split) * rng.uniform(0.8, 1.15), ln * 0.028,
                    _segment_profile, fr.mix(c0, c1, 0.6), c1, relief=0.01, rough=0.55, fold=0.3, edge=0.25,
                    mottling=0.08)
    c.disc(hastula, w * 0.035, w * 0.02, 0.0, fr.shade(col0, 0.85), relief=0.02)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    specs = (("fan_young", "young", 0.0), ("fan_mature", "mature", 0.05), ("fan_old", "old", 0.25),
             ("fan_dead", "dead", 0.0))
    for k, (name, key, wither) in enumerate(specs):
        u, v = 0.5 * (k % 2), 0.5 * (k // 2)
        tile = atlas.tile(name, u, v, u + 0.5, v + 0.5)
        with c.clipped(tile.box):
            # A dead leaf hangs folded shut: its segments close into a narrow brown brush.
            _fan(c, rng, tile, _palette(shape, key), wither, spread=0.32 * pi if key == "dead" else 1.3 * pi)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=100.0), atlas


def paint_bark(shape, size=512):
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    return leaf_base_armor(FAMILY_SEED + 5, size, (0.30, 0.24, 0.18), (0.46, 0.40, 0.32), rows=5, tint=tint, fibre=0.6)


class Plant:
    """Leaning single trunk with a flared foot and a ball of fan leaves above a dead skirt."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.r = h * 0.028 * (0.85 + 0.3 * w)
        lean = horizontal(rng.uniform(0, tau))
        bow = rng.uniform(0.02, 0.06) * (0.5 + shape["curvature"])
        self.trunk_h = h * 0.84
        self.pts = [Vector((0, 0, -0.25))] + [Vector((0, 0, self.trunk_h * t)) + lean * (bow * h * t ** 1.5)
                                              for t in [i / 10 for i in range(1, 11)]]
        self.trunk = (self.r, self.trunk_h * 0.9)
        self.top = self.pts[-1]
        span = h - self.trunk_h
        count = int(19 * (0.75 + 0.45 * shape["density"]))
        self.leaves = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.2, 0.2)
            flush = i / count
            elev = lerp(-0.3, 1.25, flush ** 0.85) + rng.uniform(-0.1, 0.1)
            self.leaves.append({"az": az, "elev": elev, "flush": flush,
                                "length": (span * 0.9 + h * 0.2) * 1.3 * lerp(1.05, 0.85, flush) * rng.uniform(0.92, 1.06),
                                "droop": (0.8 - 0.5 * flush) * (0.6 + 0.6 * shape["curvature"]),
                                "roll": rng.uniform(-0.3, 0.3),
                                "tile": LEAVES[0] if flush > 0.85 else (LEAVES[2] if flush < 0.25 else LEAVES[1])})
        self.skirt = []
        for k in range(int(5 + 8 * shape["dry"])):
            self.skirt.append({"az": rng.uniform(0, tau), "drop": rng.uniform(0.02, 0.12) * h,
                               "length": h * rng.uniform(0.2, 0.28), "roll": rng.uniform(-0.5, 0.5)})
        self.roots = [(rng.uniform(0, tau), rng.uniform(0.6, 1.0)) for _ in range(rng.randint(6, 9))]

    def _radius(self, t):
        flare = 1.0 + 0.55 * max(0.0, 1.0 - t / 0.07) ** 2
        return self.r * (1.0 - 0.15 * t) * flare * (1.0 + 0.12 * max(0.0, (t - 0.85) / 0.15))

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        n = len(self.pts)
        radii = [self._radius(max(p.z, 0.0) / self.trunk_h) for p in self.pts]
        wood.tube(self.pts, radii, [0.0] * (n - 3) + [0.03, 0.06, 0.1], (12, 8, 6)[lod], tile_len=self.r * 6.0,
                  segments=(14, 8, 5)[lod], cap=True, profile=lambda t, a: 1.0 + 0.04 * cos(a * 7.0 + t * 40.0))
        if lod < 2:
            for az, reach in self.roots[: (9, 5)[lod]]:
                d = horizontal(az)
                base = d * self.r * 0.9 + UP * 0.12
                tip = d * self.r * (1.8 + 1.4 * reach) - UP * 0.05
                wood.tube([base, base.lerp(tip, 0.5) + UP * 0.02, tip], [self.r * 0.16, self.r * 0.12, self.r * 0.07],
                          [0.0] * 3, (5, 4)[lod], segments=2, apex=False, cap=True)
        keep = (1.0, 0.7, 0.45)[lod]
        rows = (5, 3, 2)[lod]
        for i, leaf in enumerate(self.leaves):
            if int((i + 1) * keep) == int(i * keep):
                continue
            self._leaf(canopy, leaf, rows, lod)
        for i, dead in enumerate(self.skirt[: (13, 7, 4)[lod]]):
            tile = self.atlas.tiles["fan_dead"]
            out = horizontal(dead["az"])
            origin = self.top - UP * dead["drop"] + out * self.r * 0.8
            d = (out * 0.25 - UP).normalized()
            length = min(dead["length"], origin.z * 0.9)
            canopy.card(origin, d, horizontal(dead["az"] + pi / 2), length, length * self.atlas.tiles["fan_dead"].aspect,
                        tile, bend=(0.05, 0.3), flutter=(0.0, 0.3), cup=-0.2, twist=dead["roll"], rows=max(1, rows - 1),
                        thick=0.003, face=out)
        return wood, canopy

    def _leaf(self, canopy, leaf, rows, lod):
        tile = self.atlas.tiles[leaf["tile"]]
        d = direction(leaf["az"], leaf["elev"])
        origin = self.top + horizontal(leaf["az"]) * self.r * 0.5 + UP * 0.05
        length = leaf["length"]
        half = length * tile.aspect * (1.15 if lod == 2 else 1.0)
        droop = safe_droop(origin.z, leaf["elev"], length, leaf["droop"])
        canopy.card(origin, d, horizontal(leaf["az"] + pi / 2), length, half, tile, bend=(0.1, 1.0),
                    flutter=(0.0, 1.0), droop=droop, cup=0.25, twist=leaf["roll"], outward=self.top - UP * 0.6,
                    soft=0.35, rows=rows, thick=0.004, face=UP)
