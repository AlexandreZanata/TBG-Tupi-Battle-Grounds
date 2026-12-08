"""Tileable dead-wood surfaces for snags, logs and burnt stands (Seamless Frontier).

`deadwood` is sun-bleached, weather-checked heartwood with a twisting fibre grain and a few
remnant bark plates; `charred` is alligatored charcoal in blocky checks with ash in the
hollows; `living_bark` is a fissured rough bark for hardy living trees. All wrap on both
axes so the tube UV repeat is seamless, and return the `bark_maps` dictionary.
"""

import numpy as np

from . import canvas as cv
from .textures import bark_maps


def _grain(rng, size, twist):
    """Long fibre grain whose direction drifts with `twist` (spiral-grained dead wood)."""
    y, x = np.mgrid[0:size, 0:size] / size
    warp = cv.fbm(rng, size, 3, octaves=3) * 0.35 + cv.fbm(rng, size, 9, octaves=2) * 0.08
    phase = (x + twist * y + warp) * 22.0
    fibres = (0.5 + 0.5 * np.sin(phase * np.pi * 2.0)) * 0.5 + 0.5 * cv.fbm(rng, size, 30, octaves=3, stretch=10.0)
    fine = cv.fbm(rng, size, 64, octaves=2, stretch=12.0)
    return fibres, fine


def _checks(rng, size, cells, stretch, width):
    """Shrinkage checks: narrow dark cracks running mostly along the grain."""
    ridge = 1.0 - np.abs(cv.fbm(rng, size, cells, octaves=3, stretch=stretch) * 2.0 - 1.0)
    return np.clip((ridge - (1.0 - width)) / width, 0.0, 1.0)


def deadwood(seed, size, tint=(1.0, 1.0, 1.0), bark_left=0.18, warmth=0.0):
    rng = np.random.default_rng(seed)
    fibres, fine = _grain(rng, size, 0.35)
    cracks = _checks(rng, size, 5, 9.0, 0.08)
    weather = cv.fbm(rng, size, 4, octaves=4)
    bark_mask = np.clip((cv.fbm(rng, size, 5, octaves=3) - (1.0 - bark_left)) * 9.0, 0.0, 1.0)
    silver = np.asarray((0.66, 0.63, 0.58), np.float32)
    tan = np.asarray((0.62, 0.52, 0.40), np.float32)
    rgb = silver * (1 - warmth) + tan * warmth
    rgb = rgb * (0.84 + 0.10 * fibres[..., None] + 0.10 * fine[..., None]) * (0.86 + 0.22 * weather[..., None])
    rgb = rgb * (1.0 - 0.72 * cracks[..., None])
    bark = np.asarray((0.24, 0.19, 0.15), np.float32) * (0.7 + 0.5 * fine[..., None])
    rgb = rgb * (1 - bark_mask[..., None]) + bark * bark_mask[..., None]
    height = 0.35 * fibres + 0.25 * fine + 0.2 * weather - 0.9 * cracks + 0.35 * bark_mask
    rough = 0.86 - 0.08 * fibres + 0.06 * bark_mask
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=7.0, ao_floor=0.5)


def charred(seed, size, tint=(1.0, 1.0, 1.0), ash=0.3):
    """Alligatored char: raised charcoal blocks split by deep checks, ash settled in hollows."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size, 0:size] / size
    rows, cols = 9, 6
    warp_x = cv.fbm(rng, size, 3, octaves=2) * 0.25
    warp_y = cv.fbm(rng, size, 3, octaves=2) * 0.25
    u = (x + warp_x) * cols
    v = (y + warp_y) * rows
    # Brick-offset blocks so the checks read as alligator char, not a grid.
    v_shift = v + 0.5 * (np.floor(u) % 2)
    fu, fv = u - np.floor(u), v_shift - np.floor(v_shift)
    edge = np.minimum(np.minimum(fu, 1 - fu) * 1.6, np.minimum(fv, 1 - fv))
    block = cv.smooth(np.clip(edge * 6.0, 0.0, 1.0))
    crack = 1.0 - block
    facet = cv.fbm(rng, size, 24, octaves=3)
    dust = np.clip((cv.fbm(rng, size, 6, octaves=3) - 0.5) * 3.0, 0.0, 1.0) * ash
    coal = np.asarray((0.055, 0.050, 0.046), np.float32)
    sheen = np.asarray((0.16, 0.15, 0.15), np.float32)
    ember = np.asarray((0.20, 0.09, 0.04), np.float32)
    ash_col = np.asarray((0.46, 0.44, 0.42), np.float32)
    rgb = coal + (sheen - coal) * (block * facet)[..., None] * 0.8
    rgb = rgb * (1 - crack[..., None] * 0.6) + ember * crack[..., None] * 0.35
    settle = np.clip(dust * (0.4 + crack), 0.0, 1.0)[..., None]
    rgb = rgb * (1 - settle) + ash_col * settle
    height = 0.8 * block + 0.2 * facet - 0.2 * dust
    rough = 0.78 - 0.22 * block * facet + 0.15 * settle[..., 0]
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=9.0, ao_floor=0.35)


def living_bark(seed, size, base=(0.33, 0.25, 0.19), tint=(1.0, 1.0, 1.0), plates=0.5):
    """Hardy living bark: vertical fissures between scaly plates with lichen-grey ridges."""
    rng = np.random.default_rng(seed)
    fibres = cv.fbm(rng, size, 18, octaves=4, stretch=8.0)
    ridges = 1.0 - np.abs(cv.fbm(rng, size, 8, octaves=3, stretch=5.0) * 2.0 - 1.0)
    fissure = np.clip((ridges - 0.7) * 5.0, 0.0, 1.0)
    scale = cv.fbm(rng, size, 10, octaves=3, stretch=1.5)
    grey = np.asarray((0.52, 0.50, 0.45), np.float32)
    base = np.asarray(base, np.float32)
    mix = np.clip((scale - 0.5) * 2.5 * plates + 0.2 * fibres, 0.0, 1.0)[..., None]
    rgb = base * (1 - mix) + grey * mix
    rgb = rgb * (0.6 + 0.5 * fibres[..., None]) * (1.0 - 0.55 * fissure[..., None])
    height = 0.5 * fibres + 0.4 * (1.0 - fissure) + 0.15 * scale
    rough = 0.84 + 0.08 * fissure
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=7.0)


def blend(maps_a, maps_b, amount):
    """Linear blend of two finished map sets (amount 0 = a, 1 = b); normals renormalised."""
    if amount <= 0.0:
        return maps_a
    if amount >= 1.0:
        return maps_b
    out = {}
    for key in maps_a:
        mixed = maps_a[key] * (1.0 - amount) + maps_b[key] * amount
        if key == "normal":
            vec = mixed * 2.0 - 1.0
            vec /= np.maximum(np.linalg.norm(vec, axis=-1, keepdims=True), 1e-6)
            mixed = vec * 0.5 + 0.5
        out[key] = mixed.astype(np.float32)
    return out
