"""Bake a tone-preserving skin swatch and individual brow filaments into the common PBR atlas."""

from functools import lru_cache
from pathlib import Path

import bpy
import numpy as np


@lru_cache(maxsize=2)
def source_pixels(filename):
    path = Path(__file__).resolve().parents[5] / "asset_source/characters" / filename
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = "Non-Color"
    pixels = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(image.size[1], image.size[0], 4)[:, :, :3].copy()
    bpy.data.images.remove(image)
    return pixels


@lru_cache(maxsize=1)
def swatch():
    pixels = source_pixels("skin_detail.png")
    return np.clip(
        pixels / np.maximum(np.mean(pixels, axis=(0, 1)), 0.05) - 1, -0.65, 0.65
    )


def skin_detail(u, v, front, seed):
    field = swatch()
    # Reflected domains preserve continuous color at tile edges and break up the repeat over the face.
    us = 4.7 * u + 0.11 * np.sin(9 * v + u * 3) + (seed % 149) / 149
    vs = 2.1 * v + 0.09 * np.sin(11 * u + v * 2) + (seed % 233) / 233

    def coordinate(a, size):
        return np.minimum(np.abs(np.mod(a, 2) - 1) * (size - 1), size - 1.001)

    x, y = coordinate(us, field.shape[1]), coordinate(vs, field.shape[0])
    ix, iy = x.astype(int), y.astype(int)
    fx, fy = (x - ix)[..., None], (y - iy)[..., None]
    pixels = ((1 - fx) * field[iy, ix] + fx * field[iy, ix + 1]) * (1 - fy)
    pixels += ((1 - fx) * field[iy + 1, ix] + fx * field[iy + 1, ix + 1]) * fy
    return pixels * (0.62 + 0.38 * front)[..., None]


def _value_noise(x, y, cells, rng):
    """Smooth lattice noise in [0, 1] with `cells` lattice steps per unit, tiling across the unit square."""
    lattice = rng.random((cells, cells))
    gx, gy = x * cells, y * cells
    ix, iy = np.floor(gx).astype(int), np.floor(gy).astype(int)
    fx, fy = gx - ix, gy - iy
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)

    def at(i, j):
        return lattice[j % cells, i % cells]

    top = at(ix, iy) * (1 - fx) + at(ix + 1, iy) * fx
    bottom = at(ix, iy + 1) * (1 - fx) + at(ix + 1, iy + 1) * fx
    return top * (1 - fy) + bottom * fy


def procedural_detail(u, v, front, seed):
    """Tone-preserving skin microtexture from lattice noise alone (no image input; ART-016-I06).

    Same contract as `skin_detail`: an RGB modulation around 0 on the face chart, where `u` spans about
    0.56 m of head circumference and `v` 0.255 m of height. Pores are darker and a little warmer, fine
    lines cross in two directions and melanin varies in soft patches."""
    rng = np.random.default_rng(seed)
    # Equal metric cells across and up the chart: 0.255 m / 0.565 m.
    y = v * 0.451
    pores = np.clip((_value_noise(u, y, 900, rng) - 0.70) * 3.2, 0, 1)
    pores = pores * np.clip((_value_noise(u, y, 160, rng) - 0.25) * 2.0, 0, 1)
    lines = np.abs(_value_noise(u + 0.6 * y, y - 0.6 * u, 420, rng) - 0.5)
    lines = np.clip(1 - lines / 0.035, 0, 1) * np.clip((_value_noise(u, y, 60, rng) - 0.45) * 3, 0, 1)
    blotch = _value_noise(u, y, 40, rng) - 0.5 + 0.5 * (_value_noise(u, y, 130, rng) - 0.5)
    grain = _value_noise(u, y, 520, rng) - 0.5
    tone = 0.22 * blotch + 0.10 * grain - 0.30 * pores - 0.12 * lines
    warm = np.stack((tone + 0.04 * pores, tone, tone - 0.05 * pores - 0.03 * blotch), axis=-1)
    return np.clip(warm, -0.65, 0.65) * (0.62 + 0.38 * front)[..., None]


def _segment(x, z, a, b):
    """Distance from each (x, z) to the segment a-b, and the position along it (0 to 1)."""
    ax, az = a
    dx, dz = b[0] - ax, b[1] - az
    t = np.clip(((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz), 0, 1)
    return np.hypot(x - ax - t * dx, z - az - t * dz), t


def _groove(x, z, points, width):
    """A tapered furrow through `points` on both sides of the face, strongest in its middle."""
    depth = np.zeros_like(x)
    ax = np.abs(x)
    for a, b in zip(points, points[1:]):
        d, t = _segment(ax, z, a, b)
        depth = np.maximum(depth, np.exp(-((d / width) ** 2)) * (0.55 + 0.45 * np.sin(np.pi * t)))
    return depth


def folds(x, z, front, age, frown):
    """Expression lines and folds as a 0-1 depth: always faint, deeper with age and a knitted brow.

    Each is a short furrow on the canonical face: nasolabial folds, crow's feet, forehead and glabellar
    lines, and with age the lines from the mouth corners down to the jaw.
    """
    nasolabial = _groove(x, z, ((0.0185, 1.627), (0.0255, 1.606), (0.0300, 1.589)), 0.0021)
    crow = sum(_groove(x, z, ((0.0445, 1.6565), (0.0445 + 0.009 * np.cos(a), 1.6565 + 0.009 * np.sin(a))),
                       0.0007) for a in (-0.42, 0.0, 0.40))
    ax = np.abs(x)
    forehead = sum(np.exp(-(((z - level - 220 * x * x) / 0.0007) ** 2)) * np.clip((0.038 - ax) / 0.012, 0, 1)
                   for level in (1.693, 1.700, 1.708))
    glabella = _groove(x, z, ((0.0045, 1.667), (0.0060, 1.681)), 0.0007)
    marionette = _groove(x, z, ((0.0265, 1.588), (0.0300, 1.571)), 0.0016)
    depth = (0.30 + 0.70 * age) * nasolabial + age * (0.80 * crow + 0.70 * forehead + 0.65 * marionette)
    depth += (0.25 * age + 0.6 * max(frown, 0.0)) * glabella
    return np.clip(depth, 0, 1) * front


def brow(x, z, front, seed, female=0.0):
    """Individual brow hairs; the female brow is finer and more arched, its tail thinner."""
    rng = np.random.default_rng(seed)
    opacity = np.zeros_like(x)
    count = int(235 - 70 * female)
    for sign in (-1, 1):
        cut = (
            (sign * x > 0.007)
            & (sign * x < 0.060)
            & (z > 1.662)
            & (z < 1.685)
            & (front > 0.8)
        )
        px, pz = sign * x[cut], z[cut]

        def arch(at):
            return (
                1.671 + (0.0044 + 0.0022 * female) * np.exp(-(((at - 0.036) / 0.013) ** 2)) - 0.0012 * sign
            )

        u = np.clip((px - 0.009) / 0.047, 0, 1)
        width = (0.0011 + 0.0021 * np.sin(np.pi * u) ** 0.6) * (1 - 0.30 * female * u)
        local = (
            (0.52 - 0.14 * female) * np.exp(-(((pz - arch(px)) / width) ** 2)) * np.sin(np.pi * u) ** 0.38
        )
        for _ in range(count):
            start = rng.uniform(0.009, 0.056)
            t = (start - 0.009) / 0.047
            fullness = max(0.09, np.sin(np.pi * t) ** 0.6)
            x0 = start
            z0 = arch(x0) + rng.uniform(-0.0043, 0.0015) * fullness * (1 - 0.35 * female)
            dx = rng.uniform(0.0017, 0.0058) * (0.36 + t)
            dz = rng.uniform(0.0019, 0.0047) * (1 - t) - 0.0013 * t
            along = np.clip(
                ((px - x0) * dx + (pz - z0) * dz) / (dx * dx + dz * dz), 0, 1
            )
            dist = (px - x0 - along * dx) ** 2 + (
                pz - z0 - along * dz - 0.00035 * np.sin(np.pi * along)
            ) ** 2
            fiber = np.exp(-dist / (0.00020 + rng.uniform(0, 0.00013)) ** 2) * (
                0.48 + 0.48 * np.sin(np.pi * along)
            )
            local += (1 - local) * fiber * np.clip(np.sin(np.pi * t) ** 0.44, 0.08, 0.9)
        opacity[cut] = np.clip(local, 0, 0.97)
    return opacity


def sculpt_surface(u, v):
    image = source_pixels("anatomical-face-relief.png")
    x, y = (
        np.minimum(u, 0.99999) * (image.shape[1] - 1),
        np.minimum(v, 0.99999) * (image.shape[0] - 1),
    )
    ix, iy = x.astype(int), y.astype(int)
    fx, fy = (x - ix)[..., None], (y - iy)[..., None]
    upper = (1 - fx) * image[iy, ix] + fx * image[iy, ix + 1]
    lower = (1 - fx) * image[iy + 1, ix] + fx * image[iy + 1, ix + 1]
    return upper * (1 - fy) + lower * fy
