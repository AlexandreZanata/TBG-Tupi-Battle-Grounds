"""Shared 512 px PBR texture atlas for TBG Origins primitive firearms (ART-009).

Six material zones pack into one 512 px albedo + 256 px normal + 256 px ORM atlas
so every weapon stays well inside the 384 KiB equipment budget while displaying
crisp Tupi wood carvings, stitched Capybara leather, aged Toxodon bone, hammered
dark forged iron, burnished frontier brass, and barred Terror Bird feathers.
"""

import numpy as np

from generators.sculpt.bake import linear

SIZE = 512
NORMAL_STRENGTH = 2.8

# Six clean rectangular atlas regions (u0, v0, u1, v1).
REGIONS = {
    "wood": (0.0, 0.5, 0.5, 1.0),
    "leather": (0.5, 0.5, 1.0, 1.0),
    "bone": (0.0, 0.0, 0.25, 0.5),
    "metal": (0.25, 0.0, 0.50, 0.5),
    "brass": (0.50, 0.0, 0.75, 0.5),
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
    """Deep oiled tropical hardwood with longitudinal grain and carved Tupi chevrons."""
    rows, cols = _slices("wood")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "wood")
    carving = _rgb(appearance, "bone") * 0.86
    grain = _noise(rng, max(h, w), 6)[:h, :w]
    streaks = _noise(rng, max(h, w), 26)[:h, :w]
    rings = 0.5 + 0.5 * np.sin((u * 0.24 + streaks * 5.2))
    out = base[None, None, :] * (0.70 + 0.38 * rings[..., None]) * (0.90 + 0.16 * grain[..., None])
    h_field = 0.30 * rings + 0.20 * grain

    # Carved Tupi stepped-diamond & chevron motif along the rear stock flank (v = 10%..42%).
    v_start, v_end = int(h * 0.10), int(h * 0.42)
    band = (v > v_start) & (v < v_end)
    cu = ((u % 32).astype(float) / 32.0) - 0.5
    cv = (((v - v_start) % 32).astype(float) / 32.0) - 0.5
    diamond = np.abs(cu) + np.abs(cv)
    motif_ring = (diamond < 0.44) & (diamond > 0.24)
    center_dot = diamond < 0.10
    border = (np.abs(v - v_start) <= 2) | (np.abs(v - v_end) <= 2)
    motif = (band & (motif_ring | center_dot)) | border
    out = np.where(motif[..., None], carving[None, None, :] * (0.86 + 0.14 * grain[..., None]), out)
    h_field = np.where(motif, h_field - 0.48, h_field)

    color[rows, cols] = out
    height[rows, cols] = h_field
    rough[rows, cols] = np.where(motif, 0.84, 0.74 - 0.08 * rings)
    metal[rows, cols] = 0.0


def _leather(appearance, rng, color, height, rough, metal):
    """Stitched chestnut Capybara-hide grip and forend lashing wraps."""
    rows, cols = _slices("leather")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "leather")
    stitch_col = _rgb(appearance, "bone") * 0.85
    pebble = _noise(rng, max(h, w), 7)[:h, :w]
    mottle = _noise(rng, max(h, w), 34)[:h, :w]
    diag = (u + v * 0.72) % 32.0
    seam = diag < 2.5
    out = base[None, None, :] * (0.82 + 0.26 * mottle[..., None]) * (0.93 + 0.12 * pebble[..., None])
    out = np.where(seam[..., None], out * 0.44, out)
    stitches = (np.abs(diag - 5.2) < 1.2) & ((v // 6) % 2 == 0)
    out = np.where(stitches[..., None], stitch_col[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = 0.26 * pebble - 0.55 * seam + 0.22 * stitches
    rough[rows, cols] = 0.56 - 0.10 * mottle + 0.24 * seam
    metal[rows, cols] = 0.0


def _bone(appearance, rng, color, height, rough, metal):
    """Aged Toxodon ivory-bone buttplate, reinforcement plaques and front sight."""
    rows, cols = _slices("bone")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "bone")
    stain = base * 0.54
    grain = _noise(rng, max(h, w), 9)[:h, :w]
    fissure = np.abs(np.sin(u * 0.38 + grain * 4.2))
    crack = fissure < 0.08
    age = _noise(rng, max(h, w), 36)[:h, :w]
    out = base[None, None, :] * (0.86 + 0.18 * age[..., None])
    out = np.where(crack[..., None], stain[None, None, :], out)
    color[rows, cols] = out
    height[rows, cols] = 0.18 * grain - 0.40 * crack
    rough[rows, cols] = 0.46 + 0.18 * age
    metal[rows, cols] = 0.0


def _metal(appearance, rng, color, height, rough, metal):
    """Hammered darkened forged iron barrel, lock plate, hammer and trigger."""
    rows, cols = _slices("metal")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    base = _rgb(appearance, "metal")
    hammer = _noise(rng, max(h, w), 14)[:h, :w]
    fine = _noise(rng, max(h, w), 4)[:h, :w]
    edge_wear = np.clip((hammer - 0.52) * 2.2, 0.0, 1.0)
    out = base[None, None, :] * (0.82 + 0.34 * hammer[..., None]) * (0.95 + 0.08 * fine[..., None])
    out = out + edge_wear[..., None] * 0.08
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.14 * hammer + 0.08 * fine
    rough[rows, cols] = np.clip(0.44 - 0.16 * edge_wear + 0.08 * fine, 0.24, 0.56)
    metal[rows, cols] = 0.82


def _brass(appearance, rng, color, height, rough, metal):
    """Burnished frontier bronze/brass barrel bands, muzzle collar and trigger guard."""
    rows, cols = _slices("brass")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "brass")
    patina = _noise(rng, max(h, w), 14)[:h, :w]
    brush = _noise(rng, max(h, w), 4)[:h, :w]
    # Subtle hammered ridge lines along band edges.
    ridge = np.abs(np.sin(v * 0.16)) < 0.08
    out = base[None, None, :] * (0.78 + 0.34 * patina[..., None]) * (0.95 + 0.08 * brush[..., None])
    out = np.where(ridge[..., None], out * 0.72, out)
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.22 * patina + 0.10 * brush - 0.28 * ridge
    rough[rows, cols] = np.clip(0.32 - 0.10 * patina + 0.14 * ridge, 0.18, 0.52)
    metal[rows, cols] = 0.90


def _feather(appearance, rng, color, height, rough, metal):
    """Barred Terror Bird plumage (scarlet/ochre base transitioning to dark obsidian tip)."""
    rows, cols = _slices("feather")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    vn = v.astype(float) / max(h - 1, 1)
    un = (u.astype(float) / max(w - 1, 1)) - 0.5
    base = _rgb(appearance, "feather")
    tip = _rgb(appearance, "metal") * 0.35
    quill = _rgb(appearance, "bone") * 0.90
    fine = _noise(rng, max(h, w), 5)[:h, :w]

    # Diagonal feather barb vanes radiating outward from the central rachis (un = 0).
    barb = 0.5 + 0.5 * np.sin((vn * 38.0 - np.abs(un) * 28.0) * np.pi)
    # Dark predator barring near the distal 35% of the plume.
    bar_wave = 0.5 + 0.5 * np.sin(vn * 18.0 * np.pi)
    tip_mask = np.clip((vn - 0.58) / 0.28, 0.0, 1.0)
    dark_band = np.clip(tip_mask + 0.45 * (bar_wave > 0.68) * (vn > 0.22), 0.0, 1.0)

    out = base[None, None, :] * (1.0 - dark_band[..., None]) + tip[None, None, :] * dark_band[..., None]
    out = out * (0.82 + 0.26 * barb[..., None]) * (0.94 + 0.10 * fine[..., None])
    rachis = np.abs(un) < 0.045
    out = np.where(rachis[..., None], quill[None, None, :], out)

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.38 * barb + 0.35 * rachis + 0.10 * fine
    rough[rows, cols] = np.where(rachis, 0.52, 0.78 - 0.08 * barb)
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
    _brass(appearance, rng, color, height, rough, metal)
    _feather(appearance, rng, color, height, rough, metal)

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    quarter = SIZE // 4
    # Keep albedo at 512 px for crisp Tupi carvings and feather barbs, normal at 256 px,
    # and smooth roughness/metallic ORM at 128 px so every firearm sits safely under 384 KiB.
    height_half = height.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm = np.ones((quarter, quarter, 3))
    orm[..., 1] = rough.reshape(quarter, 4, quarter, 4).mean(axis=(1, 3))
    orm[..., 2] = metal.reshape(quarter, 4, quarter, 4).mean(axis=(1, 3))
    return rgba(color), rgba(_normal(height_half)), rgba(orm)
