"""Fibre painters: twisted cord, wicker, alpha-clipped feathers and fringe (MASK material)."""

import numpy as np

from . import common
from .common import mix, rgb
from .noise import smoothstep


def cord(region):
    """Twisted cord or braid: diagonal plies with shadowed grooves."""
    params = region.params
    pitch = max(params.get("pitch", 0.004), 2.5 * max(region.texel))
    phase = np.mod((region.y + region.u * pitch * params.get("plies", 3)) / pitch, 1.0)
    ply = np.sin(phase * np.pi)
    base = rgb(params.get("base", (0.66, 0.56, 0.40)))
    fuzz = region.noise.fbm(region.x / 0.002, region.y / 0.002, 2)
    region.color[...] = base * (0.62 + 0.42 * ply[..., None]) * (0.92 + 0.12 * fuzz[..., None])
    region.height[...] = ply * 0.0006
    region.rough[...] = 0.9


def wicker(region):
    """Woven wicker: wide strips over and under, with dark gaps between them."""
    params = region.params
    pitch = params.get("pitch", 0.012)
    x, y = region.x / pitch, region.y / pitch
    fx, fy = x - np.floor(x), y - np.floor(y)
    over = np.mod(np.floor(x) + np.floor(y), 2) < 1
    strip = np.where(over, np.sin(fx * np.pi), np.sin(fy * np.pi))
    gap = np.where(over, smoothstep(0.08, 0.0, np.minimum(fy, 1 - fy)), smoothstep(0.08, 0.0, np.minimum(fx, 1 - fx)))
    base = rgb(params.get("base", (0.70, 0.56, 0.34)))
    region.color[...] = mix(base * (0.72 + 0.32 * strip[..., None]), (0.20, 0.14, 0.08), gap * 0.7)
    region.height[...] = strip * 0.0012
    region.rough[...] = 0.75


def feather(region):
    """A vane around a central rachis (u = 0.5), base at v = 0: barbs, bars and ragged notches in alpha."""
    params = region.params
    noise = region.noise
    across = (region.u - 0.5) * 2
    v = region.v
    width = np.sqrt(np.clip(v, 0, 1)) * (1 - v ** 3) * 0.98 + 0.02
    ragged = 0.08 * (noise.value(v * 40, across * 0.0) - 0.5)
    vane = (np.abs(across) < width + ragged) & (v > 0.12)
    notch = (noise.value(v * 18, np.sign(across) * 3) > 0.82) & (np.abs(across) > 0.45 * width)
    rachis = np.abs(across) < 0.05 * (1.2 - v)
    barbs = 0.5 + 0.5 * np.sin((v * 90 - np.abs(across) * 30) * np.pi * 0.5)
    base, bar = rgb(params.get("base", (0.20, 0.18, 0.16))), rgb(params.get("bar", (0.85, 0.80, 0.70)))
    bars = np.mod(v * params.get("bars", 5), 1.0) < 0.45
    tip = rgb(params.get("tip", params.get("base", (0.20, 0.18, 0.16))))
    colour = np.where(bars[..., None], bar, base)
    colour = mix(colour, tip, smoothstep(0.72, 0.95, v))
    region.color[...] = colour * (0.82 + 0.25 * barbs[..., None])
    region.color[rachis] = rgb(params.get("shaft", (0.86, 0.82, 0.72)))
    region.alpha[...] = ((vane & ~notch) | (rachis & (v < 0.97))).astype(float)
    region.height[...] = barbs * 0.0002 + rachis * 0.0005
    region.rough[...] = 0.7


def fringe(region):
    """Leather or fibre fringe: strands along v with ragged tips; gaps are cut out in alpha."""
    params = region.params
    count = params.get("strands", 12)
    phase = np.mod(region.u * count, 1.0)
    strand = np.abs(phase - 0.5) < 0.34
    tip = 0.78 + 0.18 * region.noise.value(np.floor(region.u * count) * 3.7, 0.0)
    solid = region.v < params.get("solid", 0.15)
    base = rgb(params.get("base", (0.60, 0.46, 0.32)))
    region.color[...] = base * (0.8 + 0.25 * np.sin(phase * np.pi)[..., None])
    common.mottle(region, 0.03, 0.1)
    region.alpha[...] = (solid | (strand & (region.v < tip))).astype(float)
    region.height[...] = np.sin(phase * np.pi) * 0.0005
    region.rough[...] = 0.8


PAINTERS = {"cord": cord, "wicker": wicker, "feather": feather, "fringe": fringe}
