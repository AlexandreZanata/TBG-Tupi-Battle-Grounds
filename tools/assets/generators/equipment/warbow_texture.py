"""Shared 512 px PBR texture atlas for the Arco Longo de Ipe warbow (ART-009).

Six material zones pack into one 512 px albedo + 256 px normal + 128 px ORM atlas
so the warbow stays safely within the 384 KiB equipment budget while showcasing
rich golden-amber Ipe hardwood with Tupi chevrons, stitched Capybara-leather grip
wraps, carved Toxodon-bone recurved tips, forged dark iron broadheads, tightly
braided plant-fiber bowstrings, and barred scarlet/ochre Terror Bird fletchings.
"""

import numpy as np

from generators.sculpt.bake import linear

SIZE = 512
NORMAL_STRENGTH = 2.7

# Six clean rectangular atlas regions (u0, v0, u1, v1).
REGIONS = {
    "wood": (0.0, 0.5, 0.5, 1.0),
    "leather": (0.5, 0.5, 1.0, 1.0),
    "bone": (0.0, 0.0, 0.25, 0.5),
    "metal": (0.25, 0.0, 0.50, 0.5),
    "fiber": (0.50, 0.0, 0.75, 0.5),
    "feather": (0.75, 0.0, 1.0, 0.5),
}


def _rgb(appearance, key):
    return np.array([linear(appearance[f"{key}_{c}"]) for c in ("r", "g", "b")])


def _noise(rng, size, scale):
    cells = max(2, size // scale)
    grid = rng.random((cells + 1, cells + 1))
    t = np.linspace(0.0, cells, size, endpoint=False)
    i = t.astype(int)
    f = t - i
    f = f * f * (3.0 - 2.0 * f)
    r0 = grid[i][:, i] * (1.0 - f)[None, :] + grid[i][:, i + 1] * f[None, :]
    r1 = grid[i + 1][:, i] * (1.0 - f)[None, :] + grid[i + 1][:, i + 1] * f[None, :]
    return r0 * (1.0 - f)[:, None] + r1 * f[:, None]


def _slices(name):
    u0, v0, u1, v1 = REGIONS[name]
    return slice(int(round(v0 * SIZE)), int(round(v1 * SIZE))), slice(int(round(u0 * SIZE)), int(round(u1 * SIZE)))


def _wood(appearance, rng, color, height, rough, metal):
    """Dense golden-brown Ipe hardwood with longitudinal sapwood grain and Tupi bands."""
    rows, cols = _slices("wood")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "wood")
    carving = _rgb(appearance, "bone") * 0.90
    grain = _noise(rng, max(h, w), 10)[:h, :w]
    streaks = _noise(rng, max(h, w), 28)[:h, :w]
    rings = 0.5 + 0.5 * np.sin((u * 0.24 + streaks * 4.4))
    # Subtle warm-to-deep heartwood variation along the bow limbs.
    heart = 0.90 + 0.16 * np.sin(v * 0.05 + streaks * 1.6)
    out = base[None, None, :] * heart[..., None] * (0.76 + 0.30 * rings[..., None]) * (0.94 + 0.10 * grain[..., None])
    h_field = 0.26 * rings + 0.14 * grain

    # Crisp carved Tupi double-diamond bands flanking the bow riser fades (v = 29%..39% and 61%..71%).
    lower_band = (v > int(h * 0.29)) & (v < int(h * 0.39))
    upper_band = (v > int(h * 0.61)) & (v < int(h * 0.71))
    band = lower_band | upper_band
    cu = ((u % 32).astype(float) / 32.0) - 0.5
    cv = ((v % 24).astype(float) / 24.0) - 0.5
    diamond = np.abs(cu) + np.abs(cv)
    motif_ring = (diamond < 0.44) & (diamond > 0.28)
    border = (
        (np.abs(v - int(h * 0.29)) <= 1) | (np.abs(v - int(h * 0.39)) <= 1)
        | (np.abs(v - int(h * 0.61)) <= 1) | (np.abs(v - int(h * 0.71)) <= 1)
    )
    motif = (band & motif_ring) | border
    out = np.where(motif[..., None], carving[None, None, :] * (0.86 + 0.14 * grain[..., None]), out)
    h_field = np.where(motif, h_field - 0.44, h_field)

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = h_field
    rough[rows, cols] = np.where(motif, 0.82, 0.58 - 0.08 * rings)
    metal[rows, cols] = 0.0


def _leather(appearance, rng, color, height, rough, metal):
    """Stitched Capybara-leather bow riser grip wrap with diagonal lacing seams."""
    rows, cols = _slices("leather")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "leather")
    stitch_col = _rgb(appearance, "fiber") * 0.92
    pebble = _noise(rng, max(h, w), 10)[:h, :w]
    mottle = _noise(rng, max(h, w), 36)[:h, :w]
    diag = (u + v * 0.68) % 30.0
    seam = diag < 2.4
    out = base[None, None, :] * (0.84 + 0.22 * mottle[..., None]) * (0.95 + 0.09 * pebble[..., None])
    out = np.where(seam[..., None], out * 0.44, out)
    stitches = (np.abs(diag - 5.0) < 1.2) & ((v // 6) % 2 == 0)
    out = np.where(stitches[..., None], stitch_col[None, None, :], out)

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.26 * pebble - 0.55 * seam + 0.22 * stitches
    rough[rows, cols] = 0.56 - 0.10 * mottle + 0.24 * seam
    metal[rows, cols] = 0.0


def _bone(appearance, rng, color, height, rough, metal):
    """Carved Toxodon ivory-bone recurved limb tips (siyahs) and arrow rest."""
    rows, cols = _slices("bone")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "bone")
    stain = base * 0.55
    grain = _noise(rng, max(h, w), 9)[:h, :w]
    fissure = np.abs(np.sin(u * 0.36 + grain * 4.0))
    crack = fissure < 0.08
    age = _noise(rng, max(h, w), 36)[:h, :w]
    out = base[None, None, :] * (0.86 + 0.18 * age[..., None])
    out = np.where(crack[..., None], stain[None, None, :], out)
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.18 * grain - 0.40 * crack
    rough[rows, cols] = 0.44 + 0.18 * age
    metal[rows, cols] = 0.0


def _metal(appearance, rng, color, height, rough, metal):
    """Hammered dark forged iron leaf-broadhead and arrow collar."""
    rows, cols = _slices("metal")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    base = _rgb(appearance, "metal")
    hammer = _noise(rng, max(h, w), 14)[:h, :w]
    fine = _noise(rng, max(h, w), 4)[:h, :w]
    edge_wear = np.clip((hammer - 0.50) * 2.3, 0.0, 1.0)
    out = base[None, None, :] * (0.82 + 0.34 * hammer[..., None]) * (0.95 + 0.08 * fine[..., None])
    out = out + edge_wear[..., None] * 0.09
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.18 * hammer + 0.08 * fine
    rough[rows, cols] = np.clip(0.40 - 0.16 * edge_wear + 0.08 * fine, 0.20, 0.54)
    metal[rows, cols] = 0.86


def _fiber(appearance, rng, color, height, rough, metal):
    """Tightly braided golden-tan plant-fiber bowstring and sinew limb lashings."""
    rows, cols = _slices("fiber")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "fiber")
    # Crisp helical double-braid cord texture readable on both string and limb wraps.
    braid_a = 0.5 + 0.5 * np.sin(u * 0.42 + v * 0.65)
    braid_b = 0.5 + 0.5 * np.sin(-u * 0.42 + v * 0.65)
    twist = 0.55 * braid_a + 0.45 * braid_b
    fine = _noise(rng, max(h, w), 10)[:h, :w]
    out = base[None, None, :] * (0.74 + 0.34 * twist[..., None]) * (0.95 + 0.08 * fine[..., None])
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.48 * twist + 0.12 * fine
    rough[rows, cols] = 0.86
    metal[rows, cols] = 0.0


def _feather(appearance, rng, color, height, rough, metal):
    """Barred Terror Bird arrow fletching (scarlet-ochre base with obsidian predator bars)."""
    rows, cols = _slices("feather")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    vn = v.astype(float) / max(h - 1, 1)
    un = (u.astype(float) / max(w - 1, 1)) - 0.5
    base = _rgb(appearance, "feather")
    tip = _rgb(appearance, "metal") * 0.30
    quill = _rgb(appearance, "bone") * 0.92
    fine = _noise(rng, max(h, w), 9)[:h, :w]

    barb = 0.5 + 0.5 * np.sin((vn * 36.0 - np.abs(un) * 26.0) * np.pi)
    bar_wave = 0.5 + 0.5 * np.sin(vn * 16.0 * np.pi)
    tip_mask = np.clip((vn - 0.62) / 0.26, 0.0, 1.0)
    dark_band = np.clip(tip_mask + 0.52 * (bar_wave > 0.64) * (vn > 0.18), 0.0, 1.0)

    out = base[None, None, :] * (1.0 - dark_band[..., None]) + tip[None, None, :] * dark_band[..., None]
    out = out * (0.82 + 0.26 * barb[..., None]) * (0.94 + 0.10 * fine[..., None])
    rachis = np.abs(un) < 0.05
    out = np.where(rachis[..., None], quill[None, None, :], out)

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.38 * barb + 0.35 * rachis + 0.10 * fine
    rough[rows, cols] = np.where(rachis, 0.50, 0.76 - 0.08 * barb)
    metal[rows, cols] = 0.0


def _normal(height):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * NORMAL_STRENGTH
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * NORMAL_STRENGTH
    normal = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal * 0.5 + 0.5


def paint(appearance, seed):
    """Return (color, normal, orm) as RGBA float arrays, rows bottom-up."""
    rng = np.random.default_rng(seed)
    color = np.zeros((SIZE, SIZE, 3))
    height = np.zeros((SIZE, SIZE))
    rough = np.full((SIZE, SIZE), 0.7)
    metal = np.zeros((SIZE, SIZE))
    _wood(appearance, rng, color, height, rough, metal)
    _leather(appearance, rng, color, height, rough, metal)
    _bone(appearance, rng, color, height, rough, metal)
    _metal(appearance, rng, color, height, rough, metal)
    _fiber(appearance, rng, color, height, rough, metal)
    _feather(appearance, rng, color, height, rough, metal)

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    quarter = SIZE // 4
    height_half = height.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm = np.ones((quarter, quarter, 3))
    orm[..., 1] = rough.reshape(quarter, 4, quarter, 4).mean(axis=(1, 3))
    orm[..., 2] = metal.reshape(quarter, 4, quarter, 4).mean(axis=(1, 3))
    return rgba(color), rgba(_normal(height_half)), rgba(orm)
