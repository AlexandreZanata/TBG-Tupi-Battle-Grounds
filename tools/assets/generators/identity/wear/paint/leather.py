"""Leather painters: tanned and treated hide with grain, creases, burnished edges and stitch rows, and the
pebbled dinosaur leather of the Colossus set."""

import numpy as np

from . import common
from .common import mix, rgb
from .noise import smoothstep

TAN = (0.66, 0.52, 0.38)


def _grain(region, base, pore=0.0018):
    noise = region.noise
    fine = noise.fbm(region.x / pore, region.y / pore, 2)
    first, second, _ = noise.cells(region.x / (pore * 2.5), region.y / (pore * 2.5))
    pores = smoothstep(0.25, 0.0, first)
    folds = noise.fbm(region.x / 0.06, region.y / 0.035, 4)
    crease = (smoothstep(0.60, 0.70, folds) - smoothstep(0.70, 0.80, folds)) * 0.5
    colour = rgb(base) * (0.88 + 0.16 * fine[..., None]) * (1 - 0.10 * pores[..., None])
    colour = colour * (1 - 0.22 * crease[..., None])
    region.color[...] = colour
    region.height[...] = fine * 0.0002 - pores * 0.00015 - crease * 0.0006 + folds * 0.0007
    return crease


def leather(region):
    """Tanned or treated hide. Params: base, oil (0 dry .. 1 oiled), edge (burnished rim colour), stitch
    (sides), tooling (u positions of tooled lines), grime (sides)."""
    params = region.params
    _grain(region, params.get("base", TAN))
    common.mottle(region, 0.08, params.get("mottle", 0.10))
    oil = params.get("oil", 0.3)
    region.rough[...] = 0.72 - 0.25 * oil + 0.06 * region.noise.value(region.x / 0.02, region.y / 0.02)
    rim = params.get("edge")
    if rim is not None:
        common.edge_wear(region, params.get("edge_width", 0.006), rim, 0.7)
    for position in params.get("tooling", ()):
        line = np.abs(region.u - position) * region.size[0] < 0.0012
        region.height[line] -= 0.0005
        region.color[line] = region.color[line] * 0.7
    if params.get("stitch"):
        common.stitches(region, params["stitch"], params.get("stitch_inset", 0.005),
                        colour=params.get("thread", (0.82, 0.74, 0.58)))
    for side, reach in params.get("grime", ()):
        common.grime(region, side, reach, 0.35)
    for side, width in params.get("hems", ()):
        common.hem(region, side, width, stitch=False)


def dino(region):
    """Pebbled dinosaur leather: raised round scales in fine cells, darker crevices, olive-grey mottling."""
    params = region.params
    base = rgb(params.get("base", (0.58, 0.55, 0.46)))
    scale = params.get("scale", 0.006)
    first, second, ident = region.noise.cells(region.x / scale, region.y / scale)
    pebble = smoothstep(0.55, 0.05, first)
    crevice = smoothstep(0.08, 0.0, second - first)
    tone = base * (0.86 + 0.22 * ident[..., None])
    region.color[...] = mix(tone * (0.9 + 0.15 * pebble[..., None]), base * 0.42, crevice * 0.8)
    common.mottle(region, 0.06, 0.12)
    region.height[...] = pebble * 0.0012 - crevice * 0.0004
    region.rough[...] = 0.66 - 0.1 * pebble
    if params.get("stitch"):
        common.stitches(region, params["stitch"], 0.007, pitch=0.01, colour=(0.25, 0.20, 0.15))
    rim = params.get("edge")
    if rim is not None:
        common.edge_wear(region, 0.008, rim, 0.6)


PAINTERS = {"leather": leather, "dino": dino}
