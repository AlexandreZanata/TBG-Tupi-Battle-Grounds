"""Ephedra: desert joint-fir, a broom shrub of jointed green stems (Gnetales).

Interpretation (joint-firs have a fossil record from the Early Cretaceous and remain
desert specialists): a low woody base of grey, fibrous stems that splits into dense brooms
of slender, jointed, photosynthetic green twigs. The leaves are reduced to tiny brown
scale pairs at the nodes; female plants carry small fleshy red seed cones in pairs.
Sun and dust dull the stems to sage (`dry`). Wind class `shrub`.
"""

from math import pi
from random import Random

from . import sprays
from . import weathering as wx
from . import woods
from .atlas import Atlas
from .shrubs import ShrubPlant

SPEC = {
    "wind": "shrub",
    "atlas_px": 512,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("twigs", "foliage"),
}
FAMILY_SEED = 630303
STEMS = ((0.30, 0.42, 0.20), (0.50, 0.58, 0.30))
FORM = {"stems": (6, 10), "spread": (0.1, 0.65), "reach": (0.32, 0.5), "forks": (2, 3), "fork_len": (0.4, 0.6),
        "radius": 0.028, "card": (0.55, 0.75), "cards_per_tip": (2, 3), "fill": 1, "card_up": 1.1,
        "card_droop": 0.05, "bend_base": 0.1, "tiles": ("spray_0", "spray_1", "spray_2")}


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k in range(3):
        tile = atlas.tile(f"spray_{k}", k / 3, 0.0, (k + 1) / 3, 1.0)
        bx, by = tile.base
        with c.clipped(tile.box):
            sprays.fascicle(c, rng, (bx, by + 0.004), pi / 2, tile.length * 0.95, tile.width * 0.016, STEMS,
                            count=14, spread=0.5, joints=8, cone=0.22 if k == 2 else 0.0)
    wx.dust(c, shape["dry"] * 0.6, FAMILY_SEED + 1)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=60.0), atlas


def paint_bark(shape, size=512):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return woods.living_bark(FAMILY_SEED + 2, size, base=(0.40, 0.34, 0.27), tint=tint, plates=0.8)


class Plant(ShrubPlant):
    def __init__(self, shape, seed, atlas):
        super().__init__(shape, seed, atlas, FORM)
