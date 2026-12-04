"""Tileable stem surfaces shared by several families (armoured cycadophyte stems)."""

import numpy as np

from . import canvas as cv
from .textures import bark_maps


def leaf_base_armor(seed, size, base_rgb, scar_rgb, rows=7, tint=(1.0, 1.0, 1.0), fibre=0.35):
    """Persistent rhombic leaf bases in a helical lattice, each with a pale central scar.

    The lattice wraps on both axes (integer cell counts) so the tube UV repeat is seamless.
    """
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / size
    cols = rows
    p = x * cols + y * rows
    q = x * cols - y * rows
    fp, fq = p - np.floor(p), q - np.floor(q)
    edge = np.minimum(np.minimum(fp, 1 - fp), np.minimum(fq, 1 - fq))
    cushion = cv.smooth(np.clip(edge * 4.0, 0, 1))
    centre = np.hypot(fp - 0.5, (fq - 0.5) * 1.6)
    scar = np.clip(1.0 - centre * 7.0, 0, 1)
    upper = np.clip((fp + fq - 1.0) * 1.2, -1, 1)
    noise = cv.fbm(rng, size, 16, octaves=4)
    fibres = cv.fbm(rng, size, 24, octaves=3, stretch=6.0)
    height = 0.55 * cushion + 0.15 * upper * cushion - 0.25 * scar + 0.12 * noise + fibre * 0.1 * fibres
    base = np.asarray(base_rgb, np.float32)
    scar_col = np.asarray(scar_rgb, np.float32)
    rgb = base * (0.72 + 0.32 * cushion[..., None]) * (0.85 + 0.3 * noise[..., None])
    rgb = rgb * (1 - 0.6 * scar[..., None]) + scar_col * 0.6 * scar[..., None]
    rgb = rgb * (0.9 + 0.2 * fibres[..., None])
    rough = 0.78 + 0.12 * (1 - cushion)
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=5.0)
