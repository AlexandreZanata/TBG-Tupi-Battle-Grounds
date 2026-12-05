"""The ART-016 tint mask in the atlas UVs (`TEXCOORD_0`): R skin, G iris, B lips, A scalp.

The left square is the body bake, whose skin weight comes from the sculpt paint; the right square holds
the survivor patch tiles, whose meaning is fixed by tile (`survivor.patches.TILES`).
"""

import numpy as np

from generators.humanoid.survivor import hair as scalp
from generators.humanoid.survivor.patches import TILES

ATLAS_SQUARES = 2
# (R skin, G iris, B lips) per patch tile. The `ear` tile holds only the finger nails (hands.py).
TILE_CHANNELS = {
    "face": (1, 0, 0), "skin": (1, 0, 0), "vermilion": (1, 0, 1), "oral_cavity": (1, 0, 0),
    "lid": (1, 0, 0), "lips": (1, 0, 1), "iris": (0, 1, 0),
}
# The scalp hairline of a man's short crop (`survivor.hair.hairline`, outfit 0).
SCALP_SOFTNESS_M = 0.004
# Ear opening in the scalp: centre (head angle, reference height) and radii (radians, metres).
EAR_THETA, EAR_Z = np.radians(80.0), 1.637
EAR_RADII = (np.radians(14.0), 0.033)


def _tile_grid(x0, y0, x1, y1, width, height, pad=2):
    lo_x, hi_x = round(x0 * width), round(x1 * width)
    lo_y, hi_y = round(y0 * height), round(y1 * height)
    xs = (np.arange(lo_x - pad, hi_x + pad) + 0.5 - lo_x) / (hi_x - lo_x)
    ys = (np.arange(lo_y - pad, hi_y + pad) + 0.5 - lo_y) / (hi_y - lo_y)
    u, v = np.meshgrid(np.clip(xs, 0, 1), np.clip(ys, 0, 1))
    return (slice(lo_y - pad, hi_y + pad), slice(lo_x - pad, hi_x + pad)), u, v


def scalp_at(theta, z, softness=SCALP_SOFTNESS_M):
    """Hair-bearing scalp at head angle `theta` and reference height `z`, ears excluded."""
    edge = scalp.hairline(theta, 0, 0.0)
    weight = np.clip((z - edge) / softness + 0.5, 0, 1)
    # The ear and the skin just around it, measured on the canonical head (head angle, height).
    reach = np.hypot((np.abs(theta) - EAR_THETA) / EAR_RADII[0], (z - EAR_Z) / EAR_RADII[1])
    ear = 1 - np.clip((reach - 1.0) / 0.30, 0, 1)
    return weight * (1 - ear * ear * (3 - 2 * ear))


def scalp_weight(u, v):
    """Hair-bearing scalp on the face chart (same chart as `face_paint`)."""
    return scalp_at((u - 0.5) * 2 * np.pi, 1.50 + 0.255 * v)


def skin_weight(skin_bake):
    """The body bake's skin weight, scaled so bare skin is exactly 1 like the patch tiles.

    The bake lands a little under 1 on skin (0.97); left so, the client would keep 3 % of the painted base
    on the body and not on the head patch, a step at the seam under a pale tone."""
    full = np.median(skin_bake[skin_bake > 0.5]) if (skin_bake > 0.5).any() else 1.0
    return np.clip(skin_bake / full, 0, 1)


def atlas_mask(skin_bake):
    """Bottom-up float RGBA mask of the full atlas from the body square's skin-weight bake."""
    size = skin_bake.shape[0]
    width = size * ATLAS_SQUARES
    mask = np.zeros((size, width, 4), dtype=np.float32)
    mask[:, :size, 0] = skin_weight(skin_bake)
    for tile, (x0, y0, x1, y1) in TILES.items():
        channels = TILE_CHANNELS.get(tile)
        if channels is None:
            continue
        region, u, v = _tile_grid(x0, y0, x1, y1, width, size)
        for index, value in enumerate(channels):
            mask[region + (index,)] = value
        if tile == "face":
            mask[region + (3,)] = scalp_weight(u, v)
    return mask
