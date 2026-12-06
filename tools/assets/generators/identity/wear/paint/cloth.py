"""Woven fibre painters: homespun linen, twill canvas and the Guardian's ceremonial weave with its original
Origins motif bands. Fields take the dye; stitches, patches and motif threads keep their colour."""

import numpy as np

from . import common
from .common import mix, rgb
from .noise import smoothstep

LINEN = (0.80, 0.74, 0.62)


def _pitch(region, wanted):
    """Thread pitch in metres, never finer than about two texels (no aliasing)."""
    return max(wanted, 2.2 * max(region.texel))


def weave(region, pitch, twill=False, slub=0.35):
    """Over-under thread relief in [0, 1] (plain or twill) with uneven slubbed weft."""
    x, y = region.x / pitch, region.y / pitch
    noise = region.noise
    thick = 1.0 + slub * (noise.value(x * 0.08, np.floor(y) * 3.1) - 0.5) * 2
    warp = np.cos(np.pi * (x - np.floor(x) - 0.5)) ** 2
    weft = np.cos(np.pi * (y - np.floor(y) - 0.5)) ** 2 * thick
    if twill:
        over = (np.mod(np.floor(x) + np.floor(y), 3) < 2)
    else:
        over = (np.mod(np.floor(x) + np.floor(y), 2) < 1)
    return np.where(over, warp, weft).clip(0, 1.3)


def _patches(region, patches):
    """Sewn-on patches [(u0, v0, u1, v1, colour, kind)]: own colour, running stitch border, no dye."""
    for u0, v0, u1, v1, colour, kind in patches:
        du = np.minimum(region.u - u0, u1 - region.u) * region.size[0]
        dv = np.minimum(region.v - v0, v1 - region.v) * region.size[1]
        inside = (du > 0) & (dv > 0)
        edge = np.minimum(du, dv)
        grain = region.noise.fbm(region.x / 0.004, region.y / 0.004, 2)
        tone = rgb(colour) * (0.9 + 0.2 * grain[..., None])
        if kind == "leather":
            tone = tone * (1.0 - 0.25 * smoothstep(0.006, 0.0, edge))[..., None]
        region.color[inside] = tone[inside]
        region.height[inside] += 0.0009
        region.dye[inside] = 0.0
        mark = inside & (common.stitch_row(edge, region.x + region.y, 0.004, 0.006) > 0.5)
        region.color[mark] = rgb(colour) * 0.45
        region.rough[inside] = 0.7 if kind == "leather" else region.rough[inside]


def _field(region, base, pitch, twill):
    threads = weave(region, pitch, twill)
    region.color[...] = rgb(base) * (0.86 + 0.16 * threads[..., None])
    common.mottle(region, 0.15, 0.05)
    creases = region.noise.fbm(region.x / 0.05, region.y / 0.18, 3)
    region.color[...] = region.color * (0.94 + 0.10 * creases[..., None])
    region.height[...] = threads * 0.00035 + creases * 0.0008
    region.rough[...] = 0.92


def _finish(region):
    params = region.params
    common.seam_lines(region, params.get("seams", ()), "u")
    common.seam_lines(region, params.get("cross_seams", ()), "v")
    for side, width in params.get("hems", ()):
        common.hem(region, side, width)
    for side, reach in params.get("grime", ()):
        common.grime(region, side, reach, 0.3)
    _patches(region, params.get("patches", ()))
    for side in params.get("stitch_sides", ()):
        common.stitches(region, (side,), 0.005)
    for u, v0, v1 in params.get("lacing", ()):
        common.lacing(region, u, v0, v1)


def linen(region):
    """Light homespun linen: plain weave, slubs, soft creases (dyeable)."""
    _field(region, region.param("base", LINEN), _pitch(region, 0.0016), False)
    _finish(region)


def canvas(region):
    """Heavier twill canvas for trousers and packs."""
    _field(region, region.param("base", (0.74, 0.68, 0.56)), _pitch(region, 0.0022), True)
    _finish(region)


def _motif_band(region, centre, height, colours):
    """An original Origins band: stepped river zigzag between two lines, seed diamonds in the gaps."""
    dark, light = rgb(colours[0]), rgb(colours[1])
    along = region.x
    across = (region.v - centre) * region.size[1]
    inside = np.abs(across) < height / 2
    period = height * 1.6
    phase = np.abs(np.mod(along / period, 1.0) - 0.5) * 2
    step = np.floor(phase * 4) / 4
    zig = np.abs(across / (height / 2) - (step * 1.6 - 0.8)) < 0.22
    rails = (np.abs(np.abs(across) - height * 0.46) < height * 0.05)
    diamond = (np.abs(np.mod(along / period + 0.5, 1.0) - 0.5) * period + np.abs(across - height * 0.18)) < height * 0.14
    seed = (np.abs(np.mod(along / period + 0.5, 1.0) - 0.5) * period + np.abs(across - height * 0.18)) < height * 0.05
    region.color[inside] = mix(region.color[inside], light, 0.85)
    for mask, colour in ((zig, dark), (rails, dark), (diamond, dark), (seed, light)):
        hit = inside & mask
        region.color[hit] = colour
        region.height[hit] += 0.0004
    region.dye[inside] = 0.0


def ceremonial(region):
    """The Guardian weave: a basket-woven field with original motif bands (bands keep their colours)."""
    pitch = _pitch(region, 0.003)
    x, y = region.x / pitch, region.y / pitch
    basket = np.where(np.mod(np.floor(x / 2) + np.floor(y / 2), 2) < 1,
                      np.cos(np.pi * (x - np.floor(x) - 0.5)) ** 2, np.cos(np.pi * (y - np.floor(y) - 0.5)) ** 2)
    region.color[...] = rgb(region.param("base", (0.84, 0.78, 0.66))) * (0.85 + 0.17 * basket[..., None])
    common.mottle(region, 0.2, 0.05)
    region.height[...] = basket * 0.0005
    region.rough[...] = 0.9
    for centre, height in region.param("bands", ()):
        _motif_band(region, centre, height, region.param("motif", ((0.36, 0.14, 0.08), (0.88, 0.70, 0.36))))
    _finish(region)


PAINTERS = {"linen": linen, "canvas": canvas, "ceremonial": ceremonial}
