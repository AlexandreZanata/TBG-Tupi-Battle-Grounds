"""Weichselia: robust matonioid fern of wet coastal ground with pedate frond heads.

Interpretation (Weichselia reticulata; whole-plant reconstructions differ, Bommer's pedate
head versus Daber's radiating pinnae): stout upright petioles rise from a creeping base and
end in a head of six to ten long primary pinnae spread almost horizontally like an
umbrella (plagiotropic frond). Pinnae are elliptic with a sinuous, apically tapering
rachis and triangular secondary pinnae of small, thick, closely set pinnules with
reticulate veins. Thick, leathery laminae suggest a sun-exposed wetland fern.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp
from .textures import bark_maps

SPEC = {
    "wind": "fern",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 460606
PINNAE = ("pinna_young", "pinna_mature", "pinna_mature2", "pinna_old")
PALETTE = {"young": ((0.33, 0.43, 0.20), (0.45, 0.53, 0.26)),
           "mature": ((0.17, 0.27, 0.13), (0.26, 0.36, 0.17)),
           "old": ((0.30, 0.29, 0.15), (0.44, 0.37, 0.19))}


def _reticulate(x, y):
    return (np.abs(np.sin(x * 9 * pi + y * 3)) ** 12 + np.abs(np.sin(x * 9 * pi - y * 3 + 1.3)) ** 12) * 0.6


def _pinna(c, rng, base, angle, length, palette, rachis_w):
    col0, col1 = palette

    def pinnule(c, rng, p, a, ln, t, side):
        c.blade(p, a, ln, ln * 0.55, fr.rounded(0.95), col0, col1, veins=_reticulate, relief=0.012, rough=0.58,
                fold=0.06, edge=0.35, mottling=0.08)

    def secondary(c, rng, p, a, ln, t, side):
        pairs = max(2, int(ln * 1024 / 7.5))
        fr.pinnate(c, rng, p, a, ln, rachis_w * 0.35, pinnule, pairs, lambda u: 0.2 * (1 - 0.65 * u),
                   insert=1.15, bend=0.0, rachis_color=fr.shade(col0, 0.7), start=0.05, alternate=0.5)

    def extent(t):
        return 0.24 * np.sin(np.pi * min(max(t, 0.02), 1.0) ** 0.8) * (1.0 - 0.3 * t) + 0.02

    # Sinuous, zig-zag primary rachis: alternate secondary pinnae at the kinks.
    fr.pinnate(c, rng, base, angle, length, rachis_w, secondary, 13, extent, insert=0.95, bend=0.0,
               rachis_color=(0.30, 0.28, 0.15), start=0.04, alternate=0.5)


def _head(c, rng, tile):
    """Top view of a whole pedate head (far LODs): pinnae radiating from the petiole apex."""
    u0, v0, u1, v1 = tile.box
    centre = ((u0 + u1) * 0.5, (v0 + v1) * 0.5)
    radius = (u1 - u0) * 0.48
    for k in range(9):
        a = tau * k / 9 + rng.uniform(-0.1, 0.1)
        pal = PALETTE["mature" if k % 3 else "young"]

        def pinnule(c, rng, p, a_, ln, t, side, pal=pal):
            c.blade(p, a_, ln, ln * 0.4, fr.rounded(), pal[0], pal[1], relief=0.01)

        fr.pinnate(c, rng, centre, a, radius * rng.uniform(0.85, 1.0), 0.0025, pinnule, 12,
                   lambda t: 0.2 * np.sin(np.pi * min(max(t, 0.05), 1.0) ** 0.8), insert=1.0,
                   rachis_color=(0.3, 0.28, 0.15))


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(PINNAE):
        tile = atlas.tile(name, 0.2 * k, 0.25, 0.2 * (k + 1), 1.0)
        pal = PALETTE["young" if k == 0 else "old" if k == 3 else "mature"]
        with c.clipped(tile.box):
            bx, by = tile.base
            _pinna(c, rng, (bx, by + 0.003), pi / 2, tile.length * 0.96, pal, tile.width * 0.03)
    tile = atlas.tile("crozier", 0.8, 0.25, 1.0, 0.6)
    with c.clipped(tile.box):
        bx, by = tile.base
        c.stroke((bx, by), (bx, by + tile.length * 0.6), tile.width * 0.05, tile.width * 0.045, (0.35, 0.33, 0.17))
        fr.crozier(c, (bx + tile.width * 0.13, by + tile.length * 0.6), tile.width * 0.16, 1.7, tile.width * 0.05,
                   (0.42, 0.44, 0.22))
    for name, box in (("head", (0.0, 0.0, 0.25, 0.25)), ("head_b", (0.25, 0.0, 0.5, 0.25))):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            _head(c, rng, tile)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


def paint_bark(shape, size=512):
    """Fibrous green-brown petiole: fine longitudinal striations and pale lenticels."""
    rng = np.random.default_rng(FAMILY_SEED + 3)
    stri = cv.fbm(rng, size, 40, octaves=3, stretch=12.0)
    blotch = cv.fbm(rng, size, 5, octaves=3)
    dots = (cv.periodic_noise(rng, size, 64, 32) > 0.86).astype(np.float32)
    height = 0.5 * stri + 0.2 * blotch + 0.15 * dots
    green = np.asarray((0.30, 0.31, 0.16), np.float32)
    brown = np.asarray((0.34, 0.26, 0.16), np.float32)
    mix = np.clip(blotch * 1.4 - 0.2, 0, 1)[..., None]
    rgb = (green * (1 - mix) + brown * mix) * (0.75 + 0.4 * stri[..., None]) + 0.12 * dots[..., None]
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    return bark_maps(height, rgb, 0.7 + 0.1 * stri, tint=tint, normal_strength=4.0)


class Plant:
    """Clump of upright petioles from a creeping base, each topped by an umbrella head."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        count = int(7 * (0.7 + 0.5 * shape["density"]))
        self.stems = []
        az = rng.uniform(0, tau)
        for k in range(count):
            az += 2.39996 + rng.uniform(-0.3, 0.3)
            spread = rng.uniform(0.08, 0.38) * h * w
            base = horizontal(az) * spread * 0.5 + Vector((0, 0, -0.12))
            tall = h * rng.uniform(0.5, 0.92) * (1.0 if k else 1.08)
            lean = direction(az, pi / 2 - rng.uniform(0.05, 0.22))
            pts = arc(base, lean, tall, gravity=rng.uniform(0.0, 0.12), count=6, wobble=0.03 * h, rng=rng)
            pinnae = int(rng.uniform(6, 10))
            self.stems.append({"pts": pts, "radius": h * rng.uniform(0.010, 0.014), "pinnae": pinnae,
                               "spin": rng.uniform(0, tau), "length": h * rng.uniform(0.38, 0.5) * w,
                               "seed": rng.randrange(1 << 30)})
        self.young = [(rng.uniform(0, tau), rng.uniform(0.25, 0.45) * h) for _ in range(2)]
        self.trunk = (self.stems[0]["radius"], self.stems[0]["pts"][-1].z)

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides = (7, 5, 3)[lod]
        knob = [Vector((0, 0, -0.15)), Vector((0, 0, 0.05)), Vector((0, 0, 0.12))]
        wood.tube(knob, [self.height * 0.05, self.height * 0.045, self.height * 0.02], [0.0] * 3, sides + 2,
                  tile_len=0.4, segments=2, apex=True)
        for stem in self.stems:
            pts = stem["pts"]
            n = len(pts)
            wood.tube(pts, [stem["radius"] * lerp(1.25, 0.8, i / (n - 1)) for i in range(n)],
                      [lerp(0.0, 0.35, (i / (n - 1)) ** 1.5) for i in range(n)], sides, tile_len=0.5,
                      segments=(5, 3, 2)[lod], cap=True)
            self._head(canopy, stem, lod)
        if lod == 0:
            tile = self.atlas.tiles["crozier"]
            for az, tall in self.young:
                base = horizontal(az) * 0.05
                canopy.card(base - UP * 0.02, (UP + horizontal(az) * 0.15).normalized(), horizontal(az + pi / 2), tall,
                            tall * tile.aspect, tile, bend=(0.0, 0.5), flutter=(0.0, 0.4), rows=2, face=horizontal(az))
        return wood, canopy

    def _head(self, canopy, stem, lod):
        rng = Random(stem["seed"])
        apex = stem["pts"][-1]
        curv = self.shape["curvature"]
        if lod == 2:
            tile = self.atlas.tiles["head" if stem["seed"] % 2 else "head_b"]
            size = stem["length"] * 2.0
            canopy.card(apex - Vector((0, size * 0.5, 0.02)), Vector((0, 1, 0)), Vector((1, 0, 0)), size, size * tile.aspect,
                        tile, bend=(0.35, 0.9), flutter=(0.2, 1.0), droop=0.0, rows=1, face=UP)
            return
        count = stem["pinnae"] if lod == 0 else max(4, stem["pinnae"] - 3)
        for k in range(count):
            az = stem["spin"] + tau * k / count + rng.uniform(-0.15, 0.15)
            elev = rng.uniform(0.05, 0.3)
            tile = self.atlas.tiles[age_tile(rng, self.shape["leaf_age"], PINNAE)]
            length = stem["length"] * rng.uniform(0.85, 1.12) * (1.1 if lod else 1.0)
            canopy.card(apex + horizontal(az) * 0.02, direction(az, elev), horizontal(az + pi / 2), length,
                        length * tile.aspect * (1.1 if lod else 1.0), tile, bend=(0.35, 1.0),
                        droop=0.25 + 0.5 * curv, cup=-0.2, twist=rng.uniform(-0.15, 0.15), outward=apex - UP * 0.4,
                        soft=0.3, rows=(3, 2)[lod], face=UP)
