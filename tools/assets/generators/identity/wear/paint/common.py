"""Shared painter strokes: colours, edge distances, stitch rows, hem bands and grime (sRGB, metres)."""

import numpy as np

from .noise import band, smoothstep


def rgb(value):
    return np.asarray(value, dtype=float)


def mix(base, other, weight):
    """Blend colour arrays by a weight (array or scalar) broadcast over the channels."""
    weight = np.asarray(weight, dtype=float)
    if weight.ndim:
        weight = weight[..., None]
    return base * (1 - weight) + rgb(other) * weight


def fill(region, colour):
    region.color[...] = rgb(colour)


def edges(region):
    """Distance in metres to the nearest border of the part's texture domain (u and v sides)."""
    sx, sy = region.size
    return np.minimum(np.minimum(region.x, sx - region.x), np.minimum(region.y, sy - region.y))


def side_distance(region, side):
    """Distance in metres to one side: 'u0', 'u1', 'v0' or 'v1'."""
    sx, sy = region.size
    return {"u0": region.x, "u1": sx - region.x, "v0": region.y, "v1": sy - region.y}[side]


def stitch_row(distance, along, inset, pitch, width=0.0011, duty=0.55):
    """A dashed stitch line `inset` metres from an edge, dashes every `pitch` metres along it."""
    line = band(distance, inset, width, width * 0.5)
    dash = (np.mod(along / pitch, 1.0) < duty).astype(float)
    return line * dash


def stitches(region, sides, inset=0.006, pitch=0.007, colour=(0.30, 0.24, 0.17), depth=0.0004):
    """Stitch rows along the given sides; stitches keep their own colour and take no dye."""
    total = np.zeros(region.shape())
    for side in sides:
        along = region.y if side in ("u0", "u1") else region.x
        total = np.maximum(total, stitch_row(side_distance(region, side), along, inset, pitch))
    region.color[...] = mix(region.color, colour, total)
    region.height -= total * depth
    region.dye[...] = np.where(total > 0.5, 0.0, region.dye)
    return total


def seam_lines(region, positions, axis="u", colour=(0.30, 0.24, 0.17), pitch=0.006):
    """Sewn seams at local positions across `axis`: an indented fold with a stitch row on one side."""
    coord = region.u if axis == "u" else region.v
    span = region.size[0] if axis == "u" else region.size[1]
    along = region.y if axis == "u" else region.x
    total = np.zeros(region.shape())
    for position in positions:
        distance = np.abs(coord - position) * span
        region.height -= band(distance, 0.0, 0.0022, 0.0015) * 0.0006
        region.color[...] = mix(region.color, region.color * 0.82, band(distance, 0.0, 0.0012, 0.0008))
        total = np.maximum(total, stitch_row(distance, along, 0.0045, pitch))
    region.color[...] = mix(region.color, colour, total)
    region.dye[...] = np.where(total > 0.5, 0.0, region.dye)
    return total


def hem(region, side, width, colour=None, depth=0.0012, stitch=True):
    """A turned hem along one side: a raised band with a shadowed fold line and a stitch row."""
    distance = side_distance(region, side)
    rolled = smoothstep(width, 0.0, distance)
    region.height += np.sin(np.clip(distance / width, 0, 1) * np.pi) * depth * (distance < width)
    fold = band(distance, width, 0.0015, 0.001)
    region.color[...] = mix(region.color, region.color * 0.72, fold)
    if colour is not None:
        region.color[...] = mix(region.color, colour, rolled * 0.85)
    if stitch:
        along = region.y if side in ("u0", "u1") else region.x
        mark = stitch_row(distance, along, width * 0.6, 0.006)
        region.color[...] = mix(region.color, region.color * 0.55, mark)
    return rolled


def grime(region, side, reach, strength=0.25, colour=(0.33, 0.27, 0.20)):
    """Dirt and wear creeping in from one side (hems, soles, cuffs)."""
    distance = side_distance(region, side)
    amount = smoothstep(reach, 0.0, distance) * (0.55 + 0.45 * region.noise.fbm(region.x / 0.03, region.y / 0.03, 3))
    region.color[...] = mix(region.color, colour, amount * strength)
    return amount


def mottle(region, scale=0.12, amount=0.08):
    """Large, soft value variation (sun fade, dye unevenness)."""
    value = region.noise.fbm(region.x / scale, region.y / scale, 3)
    region.color[...] = region.color * (1.0 + (value[..., None] - 0.5) * 2 * amount)
    return value


def edge_wear(region, width, colour, amount=0.6):
    """Worn, lighter (or darker) rims along every border of the domain: plates and leather edges."""
    distance = edges(region)
    worn = smoothstep(width, 0.0, distance) * (0.6 + 0.4 * region.noise.fbm(region.x / 0.01, region.y / 0.01, 2))
    region.color[...] = mix(region.color, colour, worn * amount)
    return worn


def lacing(region, u, v0, v1, colour=(0.42, 0.33, 0.22), gap=0.008):
    """A front slit from v0 to v1 at u, crossed by a cord between eyelets (no dye on the cord)."""
    across = (region.u - u) * region.size[0]
    inside = (region.v > v0) & (region.v < v1)
    slit = inside & (np.abs(across) < gap * 0.35)
    region.color[slit] = region.color[slit] * 0.35
    region.height[slit] -= 0.001
    period = 0.018
    t = np.mod((region.v - v0) * region.size[1] / period, 1.0)
    cross = inside & ((np.abs(across - (t - 0.5) * 2 * gap) < 0.0014) | (np.abs(across + (t - 0.5) * 2 * gap) < 0.0014))
    eyelet = inside & (np.abs(np.abs(across) - gap) < 0.0018) & (np.abs(t - 0.0) < 0.12)
    region.color[cross] = colour
    region.height[cross] += 0.0008
    region.color[eyelet] = region.color[eyelet] * 0.5
    region.dye[cross | eyelet] = 0.0
