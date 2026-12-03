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


def brow(x, z, front, seed):
    rng = np.random.default_rng(seed)
    opacity = np.zeros_like(x)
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
                1.671 + 0.0044 * np.exp(-(((at - 0.036) / 0.013) ** 2)) - 0.0012 * sign
            )

        u = np.clip((px - 0.009) / 0.047, 0, 1)
        width = 0.0011 + 0.0021 * np.sin(np.pi * u) ** 0.6
        local = (
            0.52 * np.exp(-(((pz - arch(px)) / width) ** 2)) * np.sin(np.pi * u) ** 0.38
        )
        for _ in range(235):
            start = rng.uniform(0.009, 0.056)
            t = (start - 0.009) / 0.047
            fullness = max(0.09, np.sin(np.pi * t) ** 0.6)
            x0 = start
            z0 = arch(x0) + rng.uniform(-0.0043, 0.0015) * fullness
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
