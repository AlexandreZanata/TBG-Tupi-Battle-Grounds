"""Frostheath: a creeping dwarf shrub of the frozen tundra (Seamless Frontier).

Interpretation (a hardy fictional dwarf birch/willow-like angiosperm): wiry red-brown stems
creep over the ground and only their tips turn upward, so the shrub stays under the snow
pack's wind. Small, round, crenate leaves crowd the short shoots, olive in summer and
russet to wine-red in the cold; slender catkins stand on a few tips. `snow` rimes the
leaves and rests snow on the stems and over the root crown. Wind class `shrub`.
"""

from math import pi, sin, cos
from random import Random

from . import fronds as fr
from . import sprays
from . import weathering as wx
from . import woods
from .atlas import Atlas
from .shrubs import ShrubPlant

SPEC = {
    "wind": "shrub",
    "atlas_px": 512,
    "bark_px": 256,
    "lods": 2,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("twigs", "foliage"),
}
FAMILY_SEED = 650505
LEAVES = (((0.24, 0.28, 0.12), (0.36, 0.38, 0.16)), ((0.42, 0.20, 0.10), (0.56, 0.30, 0.12)),
          ((0.34, 0.10, 0.08), (0.48, 0.16, 0.10)))
TWIG = (0.30, 0.15, 0.11)
FORM = {"stems": (9, 13), "spread": (0.9, 1.3), "reach": (0.9, 1.4), "forks": (1, 2), "fork_len": (0.35, 0.5),
        "radius": 0.03, "creep": 1.0, "card": (0.5, 0.75), "cards_per_tip": (1, 2), "fill": 4, "card_up": 1.4,
        "card_droop": 0.1, "bend_base": 0.05, "tiles": ("spray_0", "spray_1", "spray_2")}


def _node(colors, catkin):
    def paint(c, rng, p, a, t, side, depth):
        nx, ny = -sin(a), cos(a)
        col = colors[rng.randrange(len(colors))]
        b = a + side * rng.uniform(0.6, 1.0)
        ln = 0.026 * rng.uniform(0.8, 1.2) * (1.1 - 0.3 * t)
        c.blade((p[0] + nx * side * 0.002, p[1] + ny * side * 0.002), b, ln, ln * 0.42, fr.rounded(0.5), col[0], col[1],
                veins=fr.pinnate_veins(6), relief=0.01, rough=0.55, edge=0.3, mottling=0.15)
        if catkin and t > 0.95 and rng.random() < catkin:
            c.blade(p, a, 0.04, 0.006, fr.linear(0.3, 0.6), (0.44, 0.30, 0.20), (0.62, 0.50, 0.34), relief=0.02,
                    rough=0.7, mottling=0.3)
    return paint


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k in range(3):
        tile = atlas.tile(f"spray_{k}", k / 3, 0.3, (k + 1) / 3, 1.0)
        bx, by = tile.base
        cols = (LEAVES[k], LEAVES[(k + 1) % 3])
        with c.clipped(tile.box):
            for j in range(2):
                sprays.twig(c, rng, (bx + (j - 0.5) * tile.width * 0.25, by + 0.004), pi / 2 + (j - 0.5) * 0.6,
                            tile.length * 0.9, tile.width * 0.03, TWIG, max_depth=2, nodes=8,
                            node=_node(cols, 0.5 if k == 0 else 0.0), branching=0.6, bend=0.5)
    if shape["snow"] > 0.0:
        wx.hoarfrost(c, shape["snow"] * 0.8, FAMILY_SEED + 1)
    atlas.tile("snow", 0.0, 0.0, 1.0, 0.3)
    wx.paint_snow(c, atlas.tiles["snow"].box, FAMILY_SEED + 2)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=70.0), atlas


def paint_bark(shape, size=256):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return woods.living_bark(FAMILY_SEED + 3, size, base=TWIG, tint=tint, plates=0.25)


class Plant(ShrubPlant):
    """A low mat of creeping stems carrying upright leafy shoots; snow lies in drifts between them."""

    def __init__(self, shape, seed, atlas):
        super().__init__(shape, seed, atlas, FORM)
        rng = Random(seed + 1)
        h, w = self.height, self.width
        self.drifts = []
        for k in range(5):
            a = rng.uniform(0, 2 * pi)
            r = h * w * rng.uniform(0.2, 1.1)
            self.drifts.append(((cos(a) * r, sin(a) * r, 0.0), h * w * rng.uniform(0.35, 0.6), rng.uniform(0.5, 1.0), a))

    def mesh(self, lod):
        wood, canopy = super().mesh(lod)
        amount = self.shape["snow"]
        if amount > 0.0:
            tile = self.atlas.tiles["snow"]
            for centre, radius, tall, a in self.drifts[: (4, 2)[lod]]:
                wx.dome(canopy, centre, radius * 0.8, self.height * 0.12 * tall * amount + 0.012, tile, sides=(13, 8)[lod],
                        rings=(4, 2)[lod], squash=(1.3, 0.85), sink=0.03, phase=a, wobble=0.07)
        return wood, canopy
