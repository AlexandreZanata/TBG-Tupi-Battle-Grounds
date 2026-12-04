"""Tempskya: Cretaceous tree fern whose "trunk" is a false trunk of stems bound in matted roots.

Interpretation (form genus for petrified false trunks; foliage rarely found attached):
a 3-6 m tapering, wide-based column made of many slender dichotomising stems wrapped in a
thick mantle of adventitious roots that flare at the base like prop roots. Leaf bases cover
the upper part of the column, so bipinnate fronds of modest size sprout along the upper
third and as a terminal tuft; withered fronds hang below the living ones. Frond placement
along the trunk versus a crown-only habit is debated; this model favours the upper third.
Clearly unlike the forest kit's single-crown tree fern.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, safe_droop, smoothstep
from .textures import bark_maps

SPEC = {
    "wind": "tree_fern",
    "atlas_px": 1024,
    "bark_px": 1024,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 450505
FRONDS = ("frond_young", "frond_mature", "frond_mature2", "frond_old")
PALETTE = {"young": ((0.36, 0.46, 0.21), (0.48, 0.57, 0.27)),
           "mature": ((0.20, 0.31, 0.14), (0.30, 0.42, 0.19)),
           "old": ((0.33, 0.27, 0.15), (0.46, 0.35, 0.19))}


def _frond(c, rng, tile, palette):
    bx, by = tile.base
    length = tile.length * 0.96
    col0, col1 = palette

    def pinnule(c, rng, p, a, ln, t, side):
        c.blade(p, a, ln, ln * 0.32, fr.rounded(0.8), col0, col1, midrib=0.0012, veins=fr.pinnate_veins(5),
                relief=0.008, rough=0.66, fold=0.1, mottling=0.1)

    def pinna(c, rng, p, a, ln, t, side):
        pairs = max(3, int(ln * 1024 / 9))
        fr.pinnate(c, rng, p, a, ln, 0.0016, pinnule, pairs, lambda u: 0.26 * (1 - 0.7 * u) * min(1, u / 0.1 + 0.4),
                   insert=0.95, bend=-side * 0.15, rachis_color=fr.shade(col0, 0.8), start=0.08, alternate=0.4)

    def extent(t):
        return 0.27 * min(1.0, t / 0.15 + 0.35) * (1.0 - 0.8 * max(0.0, (t - 0.4) / 0.6) ** 1.2)

    fr.pinnate(c, rng, (bx, by + 0.003), pi / 2 + rng.uniform(-0.03, 0.03), length, tile.width * 0.03, pinna, 14,
               extent, insert=1.0, bend=rng.uniform(-0.08, 0.08), rachis_color=(0.30, 0.25, 0.16), start=0.1,
               alternate=0.45)


def _croziers(c, rng, tile):
    bx, by = tile.base
    for k in range(3):
        x = bx + (k - 1) * tile.width * 0.28
        top = (x, by + tile.length * (0.6 + 0.1 * k))
        c.stroke((x, by), top, tile.width * 0.035, tile.width * 0.03, (0.32, 0.30, 0.16), relief=0.015)
        fr.crozier(c, (top[0] + tile.width * 0.08, top[1]), tile.width * 0.1, 1.6, tile.width * 0.03, (0.40, 0.42, 0.20))


def _cluster(c, rng, tile):
    """Far-LOD fan of simplified fronds."""
    bx, by = tile.base
    for k in range(7):
        f = k / 6 - 0.5
        pal = PALETTE["mature" if k % 3 else "young"]

        def pinnule(c, rng, p, a, ln, t, side, pal=pal):
            c.blade(p, a, ln, ln * 0.18, fr.lanceolate(), pal[0], pal[1], relief=0.008)

        fr.pinnate(c, rng, (bx + f * 0.3, by), pi / 2 - f * 2.3, tile.length * 1.6 * (1 - 0.4 * abs(f)), 0.002,
                   pinnule, 14, lambda t: 0.14 * (1 - 0.6 * t), insert=1.0, bend=f * 0.8,
                   rachis_color=(0.3, 0.25, 0.16))


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(FRONDS):
        tile = atlas.tile(name, 0.25 * k, 0.25, 0.25 * (k + 1), 1.0)
        palette = PALETTE["young" if k == 0 else "old" if k == 3 else "mature"]
        with c.clipped(tile.box):
            _frond(c, rng, tile, palette)
    tile = atlas.tile("crozier", 0.0, 0.0, 0.25, 0.25)
    with c.clipped(tile.box):
        _croziers(c, rng, tile)
    tile = atlas.tile("cluster", 0.25, 0.0, 1.0, 0.25)
    with c.clipped(tile.box):
        _cluster(c, rng, tile)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


def paint_bark(shape, size=1024):
    """Root mantle: thousands of interlaced adventitious rootlets with dark gaps between them."""
    rng = np.random.default_rng(FAMILY_SEED + 9)
    height = np.zeros((size, size), np.float32)
    shade = np.zeros((size, size), np.float32)
    y, x = np.mgrid[0:size, 0:size] / size
    for layer in range(5):
        cells = 9 + 4 * layer
        warp = cv.fbm(rng, size, 4, octaves=3) * 0.8 + cv.fbm(rng, size, 9, octaves=2) * 0.2
        lean = rng.uniform(-0.35, 0.35)
        phase = (x + lean * y + warp * 0.25 + rng.random()) * cells
        strand = np.abs(np.sin(phase * pi)) ** 0.6
        gate = cv.fbm(rng, size, 6, octaves=3, stretch=0.4) > 0.42 - 0.04 * layer
        top = strand * gate
        mask = top > height
        height = np.where(mask, top + layer * 0.08, height)
        shade = np.where(mask, rng.uniform(0.75, 1.15) * (0.7 + 0.3 * strand), shade)
    fibres = cv.fbm(rng, size, 40, octaves=3, stretch=8.0)
    dark = np.asarray((0.11, 0.08, 0.06), np.float32)
    root = np.asarray((0.36, 0.28, 0.20), np.float32)
    t = np.clip(height / max(height.max(), 1e-6), 0, 1)[..., None]
    rgb = (dark * (1 - t) + root * t) * (shade[..., None] * 0.6 + 0.5) * (0.88 + 0.24 * fibres[..., None])
    rough = 0.86 - 0.08 * t[..., 0]
    tint = (0.7 + 0.3 * shape["tint_r"], 0.7 + 0.3 * shape["tint_g"], 0.7 + 0.3 * shape["tint_b"])
    return bark_maps(height + 0.1 * fibres, rgb, rough, tint=tint, normal_strength=5.0, ao_floor=0.45)


class Plant:
    """Tapering false trunk with surface root strands, fronds along the upper third."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.r_base = h * 0.085 * (0.85 + 0.3 * w)
        self.r_top = max(0.08, h * 0.03)
        lean = horizontal(rng.uniform(0, tau))
        phase = rng.uniform(0, tau)
        self.trunk_pts = [Vector((0, 0, -0.25))] + [
            Vector((0, 0, h * t * 0.94)) + lean * (0.05 * h * t * t) + horizontal(phase + t * 4) * (0.02 * h * t)
            for t in [i / 10 for i in range(1, 11)]]
        self.trunk = (self._radius(1.0 / h), h * 0.62)
        self.strands = []
        for k in range(int(rng.uniform(11, 16))):
            az = tau * k / 14 + rng.uniform(-0.2, 0.2)
            top_t = rng.uniform(0.35, 0.8)
            self.strands.append((az, top_t, rng.uniform(-0.7, 0.7), rng.uniform(0.6, 1.0)))
        self.fronds = self._fronds(rng)

    def _radius(self, t):
        t = min(max(t, 0.0), 1.0)
        flare = 1.0 + 0.35 * max(0.0, 1.0 - t / 0.08) ** 2
        return (self.r_top + (self.r_base - self.r_top) * (1.0 - t) ** 1.7) * flare

    def _axis(self, t):
        z = t * self.height * 0.94
        pts = self.trunk_pts
        for a, b in zip(pts, pts[1:]):
            if a.z <= z <= b.z:
                return a.lerp(b, (z - a.z) / max(b.z - a.z, 1e-6))
        return pts[-1].copy()

    def _fronds(self, rng):
        h = self.height
        count = int(30 * (0.75 + 0.45 * self.shape["density"]))
        fronds = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.2, 0.2)
            u = i / count
            t = lerp(0.6, 0.99, u ** 0.8)
            fronds.append({"az": az, "t": t, "u": u, "elev": lerp(-0.2, 1.1, u) + rng.uniform(-0.12, 0.12),
                           "length": h * lerp(0.28, 0.22, u) * (0.85 + 0.3 * self.shape["width_scale"]) * rng.uniform(0.85, 1.1),
                           "tile": "frond_old" if u < 0.22 else (
                               "frond_young" if u > 0.9 else age_tile(rng, self.shape["leaf_age"], FRONDS[1:3])),
                           "droop": lerp(1.2, 0.35, u) * (0.6 + 0.8 * self.shape["curvature"])})
        return fronds

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        h = self.height
        sides, segs = (14, 9, 8)[lod], (10, 7, 6)[lod]
        radii = [self._radius(max(p.z, 0) / h) for p in self.trunk_pts]
        bends = [0.25 * smoothstep(0.35 * h, h, p.z) for p in self.trunk_pts]
        wood.tube(self.trunk_pts, radii, bends, sides, tile_len=1.2, segments=segs, apex=False,
                  profile=lambda t, a: 1.0 + 0.06 * sin(a * 7.0 + t * 11.0) + 0.04 * sin(a * 13.0 - t * 5.0))
        strands = self.strands if lod == 0 else self.strands[::2] if lod == 1 else []
        for az, top_t, twist, thick in strands:
            pts, rr, bb = [], [], []
            for j in range(7):
                f = j / 6
                t = top_t * (1 - f)
                a = az + twist * f
                r = self._radius(t) * 0.97
                if f > 0.8:
                    r += (f - 0.8) / 0.2 * self.r_base * 0.9
                p = self._axis(t) + horizontal(a) * r
                if f > 0.85:
                    p.z = lerp(p.z, -0.12, (f - 0.85) / 0.15)
                pts.append(p)
                rr.append(lerp(0.018, 0.045, f) * thick * h / 4.2)
                bb.append(0.25 * smoothstep(0.35 * h, h, p.z))
            wood.tube(pts, rr, bb, (5, 4, 3)[lod], tile_len=0.6, segments=(6, 4, 3)[lod], cap=True)
        keep = (1.0, 0.7, 0.55)[lod]
        rows = (3, 2, 1)[lod]
        for i, frond in enumerate(self.fronds):
            if int((i + 1) * keep) == int(i * keep):
                continue
            self._frond(canopy, frond, rows, lod)
        if lod < 2:
            tile = self.atlas.tiles["crozier"]
            top = self._axis(0.99) + UP * 0.05
            for k in range(3 if lod == 0 else 2):
                side = horizontal(k * 2.1)
                canopy.card(top - UP * 0.05, (UP + side * 0.2).normalized(), side.cross(UP), 0.35, 0.35 * tile.aspect,
                            tile, bend=(0.3, 0.45), flutter=(0.0, 0.4), rows=1, face=side)
        return wood, canopy

    def _frond(self, canopy, frond, rows, lod):
        tile = self.atlas.tiles[frond["tile"]]
        anchor = self._axis(frond["t"])
        r = self._radius(frond["t"])
        origin = anchor + horizontal(frond["az"]) * r * 0.85
        d = direction(frond["az"], frond["elev"])
        length = frond["length"] * (1.1 if lod == 2 else 1.0)
        droop = safe_droop(origin.z, frond["elev"], length, frond["droop"])
        canopy.card(origin, d, horizontal(frond["az"] + pi / 2), length, length * tile.aspect * (1.15 if lod == 2 else 1.0),
                    tile, bend=(lerp(0.15, 0.3, frond["u"]), 1.0), droop=droop, cup=-0.25,
                    twist=0.0, outward=anchor - UP * 0.3, soft=0.35, rows=rows, face=UP)
