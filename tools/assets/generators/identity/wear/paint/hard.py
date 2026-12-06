"""Hard-material painters: carved bone, osteoderm scutes, forged iron, engraved bronze, wood and shell.

Each part is usually one plate (or one family of identical small solids): u runs across, v along it, so
rims, keels and carvings follow the plate's own outline."""

import numpy as np

from . import common
from .common import mix, rgb
from .noise import smoothstep

IVORY = (0.86, 0.80, 0.66)


def _centred(region):
    return region.u * 2 - 1, region.v * 2 - 1


def bone(region):
    """Ivory bone: growth lines, pores, carved grooves (motif), worn rims and lacing holes."""
    params = region.params
    noise = region.noise
    x, y = _centred(region)
    warp = noise.fbm(region.x / 0.02, region.y / 0.02, 3)
    growth = 0.5 + 0.5 * np.sin((np.hypot(x * 0.8, y) * 9 + warp * 4) * np.pi)
    pores = smoothstep(0.18, 0.0, noise.cells(region.x / 0.0025, region.y / 0.0025)[0])
    base = rgb(params.get("base", IVORY))
    region.color[...] = base * (0.88 + 0.08 * growth[..., None] - 0.12 * pores[..., None])
    common.mottle(region, 0.05, 0.08)
    crown = 1 - np.clip(np.hypot(x, y) / 1.4, 0, 1)
    region.height[...] = crown * 0.0015 + growth * 0.0002 - pores * 0.0002
    region.rough[...] = 0.55 + 0.1 * pores
    _carve(region, params.get("motif", "lines"), x, y)
    common.edge_wear(region, 0.004, params.get("rim", (0.62, 0.54, 0.42)), 0.65)
    for hx, hy in params.get("holes", ()):
        hole = np.hypot((region.u - hx) * region.size[0], (region.v - hy) * region.size[1]) < 0.0022
        region.color[hole] = (0.18, 0.14, 0.10)
        region.height[hole] -= 0.0015


def _carve(region, motif, x, y):
    """Original carvings: parallel grooves, chevrons or a ring-and-dot row."""
    if motif == "none":
        return
    if motif == "chevron":
        groove = np.abs(np.mod(y * 2.5 + np.abs(x) * 1.5, 1.0) - 0.5) < 0.06
    elif motif == "dots":
        cell = np.mod(region.x / 0.012, 1.0) - 0.5, np.mod(region.y / 0.012, 1.0) - 0.5
        radius = np.hypot(*cell)
        groove = (np.abs(radius - 0.3) < 0.07) | (radius < 0.08)
        groove &= np.abs(x) < 0.7
    else:
        groove = (np.abs(np.mod(x * 3.0, 1.0) - 0.5) < 0.05) & (np.abs(y) < 0.75)
    region.color[groove] = region.color[groove] * 0.62
    region.height[groove] -= 0.0007


def osteoderm(region):
    """A bony scute: a keel along v, a pitted surface, radiating grooves and a darker worn rim."""
    params = region.params
    noise = region.noise
    x, y = _centred(region)
    base = rgb(params.get("base", (0.64, 0.58, 0.46)))
    pits = smoothstep(0.22, 0.0, noise.cells(region.x / 0.004, region.y / 0.004)[0])
    keel = np.exp(-(x / 0.18) ** 2) * (1 - 0.4 * np.abs(y))
    rays = 0.5 + 0.5 * np.cos(np.arctan2(y, x) * 14 + noise.fbm(region.x / 0.02, region.y / 0.02) * 3)
    radial = np.hypot(x, y)
    region.color[...] = base * (0.82 + 0.18 * keel[..., None] + 0.06 * rays[..., None] - 0.18 * pits[..., None])
    common.mottle(region, 0.04, 0.12)
    region.height[...] = keel * 0.003 + (1 - radial.clip(0, 1)) * 0.002 - pits * 0.0006 + rays * 0.0002
    region.rough[...] = 0.62 + 0.12 * pits
    common.edge_wear(region, 0.005, params.get("rim", (0.36, 0.31, 0.24)), 0.7)


def iron(region):
    """Forged iron: hammer dents, a darker scale, polished edges, rust blooms in low spots."""
    params = region.params
    noise = region.noise
    first, _, ident = noise.cells(region.x / 0.012, region.y / 0.012)
    dents = smoothstep(0.0, 0.6, first)
    base = rgb(params.get("base", (0.40, 0.39, 0.37)))
    region.color[...] = base * (0.85 + 0.12 * dents[..., None] + 0.06 * ident[..., None])
    common.mottle(region, 0.05, 0.10)
    region.height[...] = dents * 0.0005
    region.metal[...] = 0.92
    region.rough[...] = 0.50 + 0.12 * noise.fbm(region.x / 0.01, region.y / 0.01, 3)
    polish = common.edge_wear(region, 0.006, params.get("edge", (0.66, 0.65, 0.62)), 0.8)
    region.rough[...] = region.rough - 0.18 * polish
    rust = smoothstep(0.62, 0.78, noise.fbm(region.x / 0.02, region.y / 0.02, 4)) * (1 - polish)
    region.color[...] = mix(region.color, (0.36, 0.20, 0.10), rust * params.get("rust", 0.6))
    region.metal[...] = region.metal * (1 - rust)
    region.rough[...] = np.maximum(region.rough, rust * 0.85)
    for position in params.get("ridges", ()):
        line = np.abs(region.u - position) * region.size[0] < 0.002
        region.height[line] += 0.0008
        region.color[line] = region.color[line] * 1.25


def bronze(region):
    """Engraved bronze: warm metal, original engraved bands, green patina in the grooves."""
    params = region.params
    noise = region.noise
    base = rgb(params.get("base", (0.70, 0.50, 0.26)))
    region.color[...] = base * (0.88 + 0.14 * noise.fbm(region.x / 0.01, region.y / 0.01, 3)[..., None])
    region.metal[...] = 0.95
    region.rough[...] = 0.38
    phase = np.mod(region.x / 0.018 + np.abs(region.v - 0.5) * 2.2, 1.0)
    groove = (np.abs(phase - 0.5) < 0.07) & (np.abs(region.v - 0.5) < 0.32)
    rails = np.abs(np.abs(region.v - 0.5) - 0.38) < 0.035
    cut = groove | rails
    region.height[cut] -= 0.0006
    patina = cut | (smoothstep(0.65, 0.8, noise.fbm(region.x / 0.015, region.y / 0.015, 3)) > 0.5)
    region.color[patina] = mix(region.color[patina], (0.30, 0.48, 0.38), 0.75)
    region.metal[patina] = 0.2
    region.rough[patina] = 0.8
    common.edge_wear(region, 0.003, (0.92, 0.74, 0.46), 0.6)


def wood(region):
    """Treated wood: grain along v, darker late-wood lines, knots and worn corners."""
    params = region.params
    noise = region.noise
    warp = noise.fbm(region.x / 0.03, region.y / 0.2, 3)
    rings = 0.5 + 0.5 * np.sin((region.x / 0.004 + warp * 6) * np.pi)
    base = rgb(params.get("base", (0.52, 0.36, 0.22)))
    region.color[...] = base * (0.78 + 0.26 * rings[..., None])
    common.mottle(region, 0.06, 0.10)
    region.height[...] = rings * 0.0003
    region.rough[...] = 0.62
    common.edge_wear(region, 0.003, base * 1.25, 0.5)


def shell(region):
    """Polished shell: pale nacre with soft growth bands and a faint iridescent shift."""
    params = region.params
    noise = region.noise
    x, y = _centred(region)
    bands = 0.5 + 0.5 * np.sin((np.hypot(x, y + 1.2) * 10 + noise.fbm(region.x / 0.02, region.y / 0.02) * 2) * np.pi)
    base = rgb(params.get("base", (0.90, 0.86, 0.80)))
    tint = mix(np.broadcast_to(rgb((0.92, 0.82, 0.84)), base.shape), (0.80, 0.90, 0.88), 0.5)
    region.color[...] = mix(base * (0.9 + 0.1 * bands[..., None]), tint, bands * 0.35)
    region.height[...] = bands * 0.0002
    region.rough[...] = 0.28
    common.edge_wear(region, 0.002, (0.70, 0.64, 0.56), 0.5)


def flat(region):
    """A plain colour with soft value noise (buckles' inner faces, small fittings)."""
    params = region.params
    region.color[...] = rgb(params.get("base", (0.5, 0.5, 0.5)))
    common.mottle(region, 0.02, 0.08)
    region.metal[...] = params.get("metal", 0.0)
    region.rough[...] = params.get("rough", 0.6)


PAINTERS = {"bone": bone, "osteoderm": osteoderm, "iron": iron, "bronze": bronze, "wood": wood, "shell": shell,
            "flat": flat}
