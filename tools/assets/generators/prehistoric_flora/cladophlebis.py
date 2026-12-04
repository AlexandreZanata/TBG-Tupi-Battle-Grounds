"""Cladophlebis: delicate understory fern, a shuttlecock of arching bipinnate fronds.

Interpretation (Cladophlebis is a sterile-foliage form genus, mostly osmundaceous ferns of the
Todites/Osmunda alliance; the whole plant is rarely known): a short rhizome below ground
raising a vase of lanceolate bipinnate fronds. Pinnae are linear-lanceolate and close-set;
pinnules are attached by their whole base, slightly falcate (curved toward the pinna apex)
with a midvein and forked laterals. Young fronds unroll as croziers in the centre; withered
fronds lie outermost. Herbaceous: one canopy primitive.
"""

from math import pi, tau
from random import Random

from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, direction, horizontal, lerp, safe_droop

SPEC = {
    "wind": "fern",
    "atlas_px": 1024,
    "lods": 3,
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 480808
FRONDS = ("frond_young", "frond_mature", "frond_mature2", "frond_old")
PALETTE = {"young": ((0.37, 0.47, 0.21), (0.49, 0.57, 0.27)),
           "mature": ((0.22, 0.34, 0.15), (0.33, 0.45, 0.20)),
           "old": ((0.40, 0.33, 0.17), (0.53, 0.43, 0.22))}


def _frond(c, rng, tile, palette, slender):
    bx, by = tile.base
    length = tile.length * 0.97
    col0, col1 = palette
    pinnule = fr.blade_pinna(fr.lanceolate(0.5), 0.44, (col0, col1), veins=fr.pinnate_veins(4), midrib=0.0009,
                             rough=0.62, droop=0.38)

    def pinna(c, rng, p, a, ln, t, side):
        pairs = max(3, int(ln * 1024 / 7.0))
        fr.pinnate(c, rng, p, a, ln, 0.0013, pinnule, pairs, lambda u: 0.16 * (1 - 0.7 * u) * min(1.0, u / 0.08 + 0.5),
                   insert=0.85, bend=-side * 0.12, rachis_color=fr.shade(col0, 0.8), start=0.04, alternate=0.35)

    def extent(t):
        # Lanceolate frond: short basal pinnae, widest near a third, pinnatifid apex.
        return slender * min(1.0, 0.45 + t / 0.3) * (1.0 - 0.85 * max(0.0, (t - 0.32) / 0.68) ** 1.1) + 0.012

    fr.pinnate(c, rng, (bx, by + 0.003), pi / 2 + rng.uniform(-0.03, 0.03), length, tile.width * 0.022, pinna, 14,
               extent, insert=1.05, bend=rng.uniform(-0.06, 0.06), rachis_color=(0.30, 0.30, 0.16), start=0.07,
               alternate=0.3)


def _croziers(c, rng, tile):
    bx, by = tile.base
    for k in range(3):
        x = bx + (k - 1) * tile.width * 0.3
        top = (x, by + tile.length * (0.55 + 0.12 * k))
        c.stroke((x, by), top, tile.width * 0.03, tile.width * 0.026, (0.34, 0.34, 0.17), relief=0.015)
        fr.crozier(c, (top[0] + tile.width * 0.075, top[1]), tile.width * 0.09, 1.7, tile.width * 0.028,
                   (0.42, 0.46, 0.22))


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(FRONDS):
        tile = atlas.tile(name, 0.25 * k, 0.25, 0.25 * (k + 1), 1.0)
        palette = PALETTE["young" if k == 0 else "old" if k == 3 else "mature"]
        with c.clipped(tile.box):
            _frond(c, rng, tile, palette, (0.21, 0.24, 0.19, 0.2)[k])
    tile = atlas.tile("crozier", 0.0, 0.0, 0.25, 0.25)
    with c.clipped(tile.box):
        _croziers(c, rng, tile)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


class Plant:
    """Vase of arching fronds from a buried crown; croziers in the centre."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        count = int(14 * shape["density"])
        self.fronds = []
        az = rng.uniform(0, tau)
        for k in range(count):
            az += 2.39996 + rng.uniform(-0.25, 0.25)
            tile = age_tile(rng, shape["leaf_age"], FRONDS)
            rank = rng.random()
            old = tile == FRONDS[-1]
            # Inner fronds stand steep, outer ones spread; width_scale opens the vase.
            elev = lerp(1.35, 0.72, rank) / (0.75 + 0.25 * w) - (0.3 if old else 0.0)
            self.fronds.append({"az": az, "elev": max(0.12, elev), "tile": tile,
                                "length": h / 0.85 * rng.uniform(0.75, 1.0), "twist": rng.uniform(-0.3, 0.3),
                                "droop": lerp(0.55, 1.3, rank) * (0.6 + 0.8 * shape["curvature"]) * rng.uniform(0.85, 1.15)})
        self.croziers = [(rng.uniform(0, tau), rng.uniform(0.18, 0.3) * h) for _ in range(3)]
        self.trunk = (0.0, 0.0)

    def mesh(self, lod):
        canopy = PlantMesh()
        keep = (1.0, 1.0, 0.65)[lod]
        rows = (5, 2, 1)[lod]
        for i, frond in enumerate(self.fronds):
            if int((i + 1) * keep) == int(i * keep):
                continue
            self._frond(canopy, frond, rows, lod)
        if lod < 2:
            tile = self.atlas.tiles["crozier"]
            for az, tall in self.croziers[: 3 - lod]:
                side = horizontal(az)
                canopy.card(Vector((0, 0, -0.02)), (UP + side * 0.15).normalized(), side.cross(UP), tall,
                            tall * tile.aspect, tile, bend=(0.0, 0.4), flutter=(0.0, 0.4), rows=1, face=side)
        return None, canopy

    def _frond(self, canopy, frond, rows, lod):
        tile = self.atlas.tiles[frond["tile"]]
        origin = horizontal(frond["az"]) * 0.025 + Vector((0, 0, 0.01))
        grow = (1.0, 1.04, 1.12)[lod]
        length = frond["length"] * grow
        droop = safe_droop(origin.z, frond["elev"], length, frond["droop"], floor=0.03)
        canopy.card(origin, direction(frond["az"], frond["elev"]), horizontal(frond["az"] + pi / 2), length,
                    length * tile.aspect * grow, tile, bend=(0.0, 1.0), flutter=(0.1, 1.0), droop=droop, cup=-0.22,
                    twist=frond["twist"], outward=Vector((0, 0, -0.3)), soft=0.35, rows=rows, face=UP)
