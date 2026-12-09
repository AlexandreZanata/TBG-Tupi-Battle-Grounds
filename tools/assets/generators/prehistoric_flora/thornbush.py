"""Thornbush: frontier thorn scrub of the badlands, an umbrella of zig-zag spiny shoots.

Interpretation (a hardy fictional angiosperm shrub in the habit of thorn scrub): several
dark stems lean out from the root crown and fork into zig-zag shoots armed with paired,
pale stipular thorns at every node; tiny bipinnate leaflets crowd the young shoots and
pom-pom flower heads appear on some. Browsing and wind flatten the crown into a low
umbrella. `char` leaves a fire-scarred bush: charcoal stems, few rust-brown leaves.
Wind class `shrub`.
"""

from math import cos, pi, sin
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
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("twigs", "foliage"),
}
FAMILY_SEED = 640404
LEAF = ((0.22, 0.28, 0.12), (0.40, 0.44, 0.20))
SCORCHED_LEAF = ((0.30, 0.16, 0.08), (0.48, 0.28, 0.12))
TWIG = (0.26, 0.21, 0.17)
THORN = (0.80, 0.76, 0.66)
FORM = {"stems": (6, 9), "spread": (0.45, 1.1), "reach": (0.8, 1.0), "forks": (3, 4), "fork_len": (0.4, 0.62),
        "zigzag": 0.2, "radius": 0.02, "flat_top": 0.75, "card": (0.34, 0.48), "cards_per_tip": (3, 4), "fill": 3,
        "card_up": 0.45, "card_droop": 0.25, "bend_base": 0.15, "tiles": ("spray_0", "spray_1", "spray_2")}


def _node(leaf, density, flowers):
    def paint(c, rng, p, a, t, side, depth):
        nx, ny = -sin(a), cos(a)
        for s in (-1, 1):
            ln = 0.022 * rng.uniform(0.7, 1.1)
            c.blade((p[0] + nx * s * 0.002, p[1] + ny * s * 0.002), a + s * rng.uniform(0.9, 1.3), ln, 0.0022,
                    fr.lanceolate(0.4), THORN, fr.shade(THORN, 1.1), relief=0.01, rough=0.45)
        if rng.random() < density:
            for s in (-1, 1):
                q = (p[0] + nx * s * 0.004, p[1] + ny * s * 0.004)
                b = a + s * rng.uniform(0.5, 1.0)
                length = 0.05 * rng.uniform(0.75, 1.2)
                c.stroke(q, (q[0] + cos(b) * length, q[1] + sin(b) * length), 0.0012, 0.0008, leaf[0], relief=0.004)
                for j in range(6):
                    u = (j + 0.6) / 6.4
                    m = (q[0] + cos(b) * length * u, q[1] + sin(b) * length * u)
                    for s2 in (-1, 1):
                        c.blade(m, b + s2 * 1.0, 0.014 * (1.1 - 0.3 * u), 0.0045, fr.rounded(0.6), leaf[0], leaf[1],
                                relief=0.008, rough=0.6, mottling=0.15)
        if flowers and rng.random() < flowers:
            c.disc((p[0] + nx * 0.008, p[1] + ny * 0.008), 0.007, 0.007, 0.0, (0.92, 0.74, 0.22), relief=0.02,
                   rough=0.6, speckle=0.3)
    return paint


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    char = shape["char"]
    leaf = tuple(fr.mix(a, b, char) for a, b in zip(LEAF, SCORCHED_LEAF))
    twig_col = fr.mix(TWIG, (0.06, 0.055, 0.05), char)
    for k in range(3):
        tile = atlas.tile(f"spray_{k}", k / 3, 0.0, (k + 1) / 3, 1.0)
        bx, by = tile.base
        with c.clipped(tile.box):
            for j in range(2):
                sprays.twig(c, rng, (bx + (j - 0.5) * tile.width * 0.2, by + 0.004), pi / 2 + (j - 0.5) * 0.5,
                            tile.length * 0.92, tile.width * 0.035, twig_col, max_depth=2, nodes=7,
                            node=_node(leaf, 0.95 * (1 - 0.45 * char), 0.15 * (1 - char) if k == 1 else 0.0),
                            zigzag=0.22, branching=0.7)
    wx.dust(c, shape["dry"] * 0.5, FAMILY_SEED + 1)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=70.0), atlas


def paint_bark(shape, size=512):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    bark = woods.living_bark(FAMILY_SEED + 2, size, base=(0.27, 0.22, 0.18), tint=tint, plates=0.4)
    if shape["char"] <= 0.0:
        return bark
    return woods.blend(bark, woods.charred(FAMILY_SEED + 3, size, tint=tint, ash=0.4), shape["char"])


class Plant(ShrubPlant):
    def __init__(self, shape, seed, atlas):
        super().__init__(shape, seed, atlas, FORM)
