"""Paint material wear for the occupied frontier buildings and their fence rails."""

import numpy as np

from .builder import REGIONS


def apply(color, height, rough, ao, size, seed):
    rng = np.random.default_rng(seed + 883)
    for material in ("timber", "planks", "thatch"):
        u0, v0, u1, v1 = REGIONS[material]
        rows = slice(round(v0 * size), round(v1 * size))
        cols = slice(round(u0 * size), round(u1 * size))
        patch = color[rows, cols]
        y, x = np.mgrid[0:patch.shape[0], 0:patch.shape[1]]
        u, v = x / size, y / size
        if material == "planks":
            u, v = v, u
        # Bent growth lines and broad silvered fibres share relief, roughness and albedo.
        shift = rng.uniform(0, 6.28)
        bend = 1.35 * np.sin(v * 32 + shift) + 0.73 * np.sin(v * 73 + u * 16)
        ridges = (0.5 + 0.5 * np.sin(u * (285 if material == "thatch" else 166) + bend)) ** 2
        weather = np.clip(0.38 + 0.35 * np.sin(u * 41 + 1.1 * np.sin(v * 18 + shift))
                          + 0.27 * np.sin(u * 93 + v * 6 - shift), 0, 1)
        if material == "thatch":
            # Bleached reed tips and dark, damp roots are visible from the elevated camera.
            tip = weather * (0.48 + 0.52 * ridges)
            patch *= (0.97 - 0.16 * weather[..., None])
            patch += tip[..., None] * np.array([0.079, 0.071, 0.042])
            height[rows, cols] += 0.08 * ridges
            rough[rows, cols] = np.clip(rough[rows, cols] + 0.04 * weather, 0, 1)
        else:
            bleached = weather * (0.62 + 0.38 * ridges)
            patch *= 1.05 + 0.20 * bleached[..., None]
            patch += bleached[..., None] * np.array([0.037, 0.039, 0.033])
            height[rows, cols] += 0.065 * (ridges - 0.5)
            rough[rows, cols] = np.clip(rough[rows, cols] + 0.07 * weather, 0, 1)
            ao[rows, cols] *= 0.95 + 0.05 * ridges
