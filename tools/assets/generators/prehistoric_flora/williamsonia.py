"""Williamsonia: bennettitalean with a branching armoured stem, frond crowns and flower-like cones.

Interpretation after the Williamsonia sewardiana association (Bucklandia-type stem,
Ptilophyllum-type leaves, Williamsonia ovulate "flowers"; branching sympodial or
monopodial is disputed): a slender 2-4.5 m stem clothed in rhombic leaf bases that forks
into two to four branches. Each branch ends in a crown of stiff, narrow pinnate fronds
(linear, parallel-veined pinnules inserted close together) with one or two cup-shaped
reproductive structures of hairy bracts around a domed receptacle nested in the crown.
Bract colours are an artistic choice; no pigment is preserved.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .barks import leaf_base_armor
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, resample, smoothstep, tangent

SPEC = {
    "wind": "cycad",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("main_trunk", "structural_branches"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 440404
FRONDS = ("frond_young", "frond_mature", "frond_mature2", "frond_old")
PALETTE = {"young": ((0.38, 0.47, 0.22), (0.50, 0.57, 0.29)),
           "mature": ((0.19, 0.29, 0.15), (0.29, 0.39, 0.20)),
           "old": ((0.30, 0.32, 0.17), (0.44, 0.40, 0.22))}
BRACT = ((0.62, 0.52, 0.36), (0.50, 0.24, 0.18))


def _ptilophyllum(c, rng, tile, palette, wither=0.0):
    bx, by = tile.base
    length = tile.length * 0.96
    col0, col1 = palette

    def pinnule(c, rng, p, a, ln, t, side):
        tip_col = fr.mix(col1, (0.48, 0.38, 0.2), 0.75) if wither and t > 1 - wither else col1
        c.blade(p, a, ln, ln * 0.11, fr.linear(tip=0.2, base=0.7), col0, tip_col, veins=fr.parallel_veins(5),
                relief=0.01, rough=0.58, fold=0.1, edge=0.3, mottling=0.08)

    def extent(t):
        return 0.12 * min(1.0, t / 0.1) * (1.0 - 0.7 * max(0.0, (t - 0.55) / 0.45) ** 1.4)

    fr.pinnate(c, rng, (bx, by + 0.003), pi / 2 + rng.uniform(-0.03, 0.03), length, tile.width * 0.035, pinnule, 38,
               extent, insert=1.05, bend=rng.uniform(-0.06, 0.06), rachis_color=fr.shade(col0, 0.8), start=0.07,
               alternate=0.35)


def _bract(c, rng, tile, inner):
    bx, by = tile.base
    for k in range(3 if inner else 1):
        f = (k - (1 if inner else 0)) * 0.3
        c.blade((bx + f * tile.width * 0.4, by + 0.004), pi / 2 - f * 0.5, tile.length * (0.92 if not inner else 0.8),
                tile.width * (0.38 if not inner else 0.16), fr.lanceolate(0.55), BRACT[0], BRACT[1], midrib=0.003,
                veins=fr.parallel_veins(9), relief=0.012, rough=0.75, mottling=0.25, edge=0.3)
    # Fine hairs along the margins.
    for _ in range(160 if not inner else 90):
        x = bx + rng.uniform(-0.45, 0.45) * tile.width
        y = by + rng.uniform(0.05, 0.85) * tile.length
        c.stroke((x, y), (x + rng.uniform(-0.004, 0.004), y + rng.uniform(0.004, 0.01)), 0.0012, 0.0006,
                 (0.78, 0.70, 0.55), relief=0.004)


def _receptacle(c, rng, tile):
    c.fill(tile.box, (0.45, 0.33, 0.2), noise=0.2)
    u0, v0, u1, v1 = tile.box
    for i in range(14):
        for j in range(18):
            x = u0 + (i + 0.5 * (j % 2) + 0.5) / 14 * (u1 - u0)
            y = v0 + (j + 0.5) / 18 * (v1 - v0)
            c.disc((x, y), (u1 - u0) / 32, (v1 - v0) / 42, 0.0, (0.62, 0.50, 0.30), relief=0.02, speckle=0.2)


def _flower_card(c, rng, tile):
    bx, by = tile.base
    for k in range(9):
        f = k / 8 - 0.5
        c.blade((bx + f * tile.width * 0.25, by + 0.02), pi / 2 - f * 1.4, tile.length * 0.8, tile.width * 0.11,
                fr.lanceolate(0.55), BRACT[0], BRACT[1], veins=fr.parallel_veins(7), relief=0.012, rough=0.75)
    c.disc((bx, by + tile.length * 0.45), tile.width * 0.16, tile.length * 0.2, 0.0, (0.58, 0.46, 0.28), relief=0.03)


def _crown_card(c, rng, tile):
    bx, by = tile.base
    for k in range(7):
        f = k / 6 - 0.5
        ang = pi / 2 - f * 2.2
        length = tile.length * (1 - 0.3 * abs(f)) * 0.95
        col0, col1 = PALETTE["mature"]

        def pinnule(c, rng, p, a, ln, t, side):
            c.blade(p, a, ln, ln * 0.12, fr.linear(), col0, col1, relief=0.01, rough=0.6)

        fr.pinnate(c, rng, (bx, by + 0.01), ang, length, 0.003, pinnule, 16,
                   lambda t: 0.16 * (1 - 0.7 * t), insert=1.0, bend=f * 0.5, rachis_color=col0)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    specs = (("frond_young", PALETTE["young"], 0.0), ("frond_mature", PALETTE["mature"], 0.0),
             ("frond_mature2", PALETTE["mature"], 0.08), ("frond_old", PALETTE["old"], 0.4))
    for k, (name, palette, wither) in enumerate(specs):
        tile = atlas.tile(name, 0.2 * k, 0.3, 0.2 * (k + 1), 1.0)
        with c.clipped(tile.box):
            _ptilophyllum(c, rng, tile, palette, wither)
    for name, box, inner in (("bract", (0.8, 0.65, 1.0, 1.0), False), ("bract_inner", (0.8, 0.3, 1.0, 0.65), True)):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            _bract(c, rng, tile, inner)
    tile = atlas.tile("flower", 0.0, 0.0, 0.25, 0.3)
    with c.clipped(tile.box):
        _flower_card(c, rng, tile)
    tile = atlas.tile("crown", 0.25, 0.0, 0.75, 0.3)
    with c.clipped(tile.box):
        _crown_card(c, rng, tile)
    _receptacle(c, rng, atlas.tile("receptacle", 0.75, 0.0, 1.0, 0.3))
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


def paint_bark(shape, size=512):
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    return leaf_base_armor(FAMILY_SEED + 5, size, (0.31, 0.25, 0.18), (0.46, 0.40, 0.29), rows=12, tint=tint, fibre=0.6)


class Plant:
    """Forking armoured stem; every branch tip carries a frond crown and reproductive cups."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.radius = max(0.06, h * 0.028 * (0.8 + 0.3 * w))
        fork = h * rng.uniform(0.38, 0.55)
        lean = horizontal(rng.uniform(0, tau))
        trunk = arc(Vector((0, 0, -0.2)), (UP + lean * 0.06).normalized(), fork + 0.2, count=6, wobble=0.05 * h, rng=rng)
        self.axes = [{"pts": trunk, "r0": self.radius * 1.2, "r1": self.radius * 0.85, "b0": 0.0, "b1": 0.12}]
        self.crowns = []
        branches = 2 + (rng.random() < 0.35 * w)
        az = rng.uniform(0, tau)
        frond_len = h * 0.3 * (0.85 + 0.3 * w)
        for k in range(branches):
            az += tau / branches + rng.uniform(-0.4, 0.4)
            length = (h - fork) * rng.uniform(0.62, 0.85)
            pts = arc(trunk[-1], direction(az, rng.uniform(0.95, 1.2)), length, lift=0.35, count=5, rng=rng)
            self.axes.append({"pts": pts, "r0": self.radius * 0.82, "r1": self.radius * 0.62, "b0": 0.12, "b1": 0.3})
            if rng.random() < 0.4 and length > 0.6:
                sub_az = az + rng.choice((-1, 1)) * rng.uniform(0.6, 1.0)
                sub = arc(resample(pts, 0.55), direction(sub_az, 0.9), length * 0.55, lift=0.4, count=4, rng=rng)
                self.axes.append({"pts": sub, "r0": self.radius * 0.6, "r1": self.radius * 0.5, "b0": 0.2, "b1": 0.32})
                self.crowns.append(self._crown(rng, sub, frond_len * 0.85))
            self.crowns.append(self._crown(rng, pts, frond_len))
        self.trunk = (self.radius * 1.15, fork)

    def _crown(self, rng, axis, frond_len):
        count = int(12 * (0.75 + 0.45 * self.shape["density"]))
        fronds = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.25, 0.25)
            flush = i / count
            fronds.append({"az": az, "elev": lerp(0.05, 1.2, flush) + rng.uniform(-0.1, 0.1),
                           "length": frond_len * lerp(1.1, 0.8, flush) * rng.uniform(0.9, 1.1),
                           "droop": (0.8 - 0.5 * flush) * (0.5 + 0.8 * self.shape["curvature"]),
                           "tile": "frond_old" if flush < 0.15 else (
                               "frond_young" if flush > 0.88 else age_tile(rng, self.shape["leaf_age"], FRONDS[1:3]))})
        flowers = [{"az": rng.uniform(0, tau), "elev": rng.uniform(0.75, 1.1), "size": rng.uniform(0.12, 0.16),
                    "stalk": rng.uniform(0.18, 0.28)} for _ in range(1 + (rng.random() < 0.5))]
        return {"top": axis[-1], "heading": tangent(axis, 1.0), "fronds": fronds, "flowers": flowers}

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides, rows = (9, 7, 5)[lod], (3, 2, 1)[lod]
        for axis in self.axes:
            pts = axis["pts"]
            n = len(pts)
            wood.tube(pts, [lerp(axis["r0"], axis["r1"], i / (n - 1)) for i in range(n)],
                      [lerp(axis["b0"], axis["b1"], i / (n - 1)) for i in range(n)], sides, tile_len=0.45,
                      segments=(5, 3, 2)[lod], apex=False)
        for crown in self.crowns:
            self._dress(canopy, crown, rows, lod)
        return wood, canopy

    def _dress(self, canopy, crown, rows, lod):
        top = crown["top"]
        keep = (1.0, 1.0, 0.6)[lod]
        for i, frond in enumerate(crown["fronds"]):
            if int((i + 1) * keep) == int(i * keep):
                continue
            tile = self.atlas.tiles[frond["tile"]]
            d = direction(frond["az"], frond["elev"])
            origin = top + horizontal(frond["az"]) * self.radius * 0.4
            length = frond["length"]
            canopy.card(origin, d, horizontal(frond["az"] + pi / 2), length, length * tile.aspect * (1.2 if lod == 2 else 1),
                        tile, bend=(0.35, 1.0), droop=frond["droop"], cup=-0.3, twist=0.0, outward=top - UP * 0.3,
                        soft=0.3, rows=rows, face=UP)
        for flower in crown["flowers"]:
            self._flower(canopy, top, flower, lod)

    def _flower(self, canopy, top, flower, lod):
        d = direction(flower["az"], flower["elev"])
        size = flower["size"]
        base = top + d * flower["stalk"]
        if lod > 0:
            tile = self.atlas.tiles["flower"]
            for k in range(3 - lod):
                side = horizontal(flower["az"] + pi / 2 + k * pi / 2)
                canopy.card(base - d * size * 0.2, d, side, size * 1.6, size * 1.6 * tile.aspect, tile, bend=(0.4, 0.6),
                            flutter=(0.0, 0.2), rows=1, face=side.cross(d))
            return
        stalk = [top + d * 0.02, base]
        canopy.tube(stalk, [0.016, 0.013], [0.35, 0.4], 5, uv_box=self.atlas.tiles["receptacle"].box, segments=2,
                    cap=True)
        dome = [base, base + d * size * 0.35, base + d * size * 0.6]
        canopy.tube(dome, [size * 0.28, size * 0.3, size * 0.12], [0.4, 0.42, 0.45], 7,
                    uv_box=self.atlas.tiles["receptacle"].box, segments=3, apex=True)
        ring_side = d.cross(UP)
        ring_side = ring_side.normalized() if ring_side.length > 1e-3 else Vector((1, 0, 0))
        ring_up = d.cross(ring_side).normalized()
        for ring, (count, name, flare, scale) in enumerate(((9, "bract", 0.55, 1.0), (6, "bract_inner", 0.28, 0.8))):
            tile = self.atlas.tiles[name]
            for k in range(count):
                a = tau * (k + 0.5 * ring) / count
                radial = ring_side * cos(a) + ring_up * sin(a)
                bd = (d * cos(flare) + radial * sin(flare)).normalized()
                length = size * 1.3 * scale
                canopy.card(base + radial * size * 0.12, bd, radial.cross(bd), length, length * tile.aspect, tile,
                            bend=(0.4, 0.55), flutter=(0.0, 0.25), droop=0.0, cup=0.2, rows=2, thick=0.002,
                            face=-radial)
