"""Besta Tupi PBR texture atlas painted with numpy (ADR-0028, ART-009).

One 512 px atlas holds five material zones (`crossbow.REGIONS`):
- `wood`: weathered tropical hardwood with carved Tupi stepped-triangle inlay
- `leather`: dark chestnut stitched grip & prod wraps
- `bone`: aged carved ivory-bone buttplate and bow tips with organic grain
- `metal`: hammered dark forged iron (metallic = 0.84, roughness = 0.36)
- `fiber`: braided golden-tan vegetable-fiber cord bowstring

Height fields yield crisp tangent-space normal maps; roughness and metallic
pack into the 256 px ORM image.
"""

import numpy as np

from generators.sculpt.bake import linear

from .crossbow import REGIONS

SIZE = 512
NORMAL_STRENGTH = 2.6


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
    """Weathered hardwood grain + pale carved Tupi triangular stock motifs."""
    rows, cols = _slices("wood")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "wood")
    carving = _rgb(appearance, "bone") * 0.88
    # Longitudinal wood fibers running along v (stock length).
    grain = _noise(rng, max(h, w), 6)[:h, :w]
    streaks = _noise(rng, max(h, w), 28)[:h, :w]
    rings = 0.5 + 0.5 * np.sin((u * 0.22 + streaks * 5.0))
    out = base[None, None, :] * (0.72 + 0.36 * rings[..., None]) * (0.90 + 0.16 * grain[..., None])
    h_field = 0.30 * rings + 0.20 * grain

    # Carved Tupi geometric triangle band on the stock flank (v = 12%..42% of stock length).
    band = (v > int(h * 0.10)) & (v < int(h * 0.44))
    # Alternating chevron triangles carved into the wood.
    cell_u = (u % 36).astype(float) / 36.0
    cell_v = ((v - int(h * 0.10)) % 36).astype(float) / 36.0
    tri = np.abs(cell_u - 0.5) * 1.8 + cell_v < 0.85
    tri_inner = np.abs(cell_u - 0.5) * 1.8 + cell_v < 0.45
    border = (np.abs(v - int(h * 0.10)) <= 2) | (np.abs(v - int(h * 0.44)) <= 2)
    motif = (band & (tri & ~tri_inner)) | border
    out = np.where(motif[..., None], carving[None, None, :] * (0.85 + 0.15 * grain[..., None]), out)
    h_field = np.where(motif, h_field - 0.45, h_field)

    color[rows, cols] = out
    height[rows, cols] = h_field
    rough[rows, cols] = np.where(motif, 0.82, 0.68 - 0.08 * rings)
    metal[rows, cols] = 0.0


def _leather(appearance, rng, color, height, rough, metal):
    """Dark chestnut wrap leather with diagonal band seams and pale thread stitches."""
    rows, cols = _slices("leather")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "leather")
    stitch_col = _rgb(appearance, "fiber") * 0.90
    pebble = _noise(rng, max(h, w), 8)[:h, :w]
    mottle = _noise(rng, max(h, w), 36)[:h, :w]
    # Diagonal wrapped leather strips.
    diag = (u + v * 0.7) % 34.0
    seam = diag < 2.6
    out = base[None, None, :] * (0.84 + 0.24 * mottle[..., None]) * (0.94 + 0.10 * pebble[..., None])
    out = np.where(seam[..., None], out * 0.45, out)
    stitches = (np.abs(diag - 5.5) < 1.2) & ((v // 6) % 2 == 0)
    out = np.where(stitches[..., None], stitch_col[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = 0.25 * pebble - 0.55 * seam + 0.20 * stitches
    rough[rows, cols] = 0.56 - 0.10 * mottle + 0.25 * seam
    metal[rows, cols] = 0.0


def _bone(appearance, rng, color, height, rough, metal):
    """Aged ivory-bone buttplate and bow tips with organic fissures and warm stains."""
    rows, cols = _slices("bone")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "bone")
    stain = base * 0.56
    grain = _noise(rng, max(h, w), 10)[:h, :w]
    fissure = np.abs(np.sin(u * 0.35 + grain * 4.0))
    crack = fissure < 0.08
    age = _noise(rng, max(h, w), 40)[:h, :w]
    out = base[None, None, :] * (0.86 + 0.18 * age[..., None])
    out = np.where(crack[..., None], stain[None, None, :], out)
    color[rows, cols] = out
    height[rows, cols] = 0.18 * grain - 0.40 * crack
    rough[rows, cols] = 0.48 + 0.18 * age
    metal[rows, cols] = 0.0


def _metal(appearance, rng, color, height, rough, metal):
    """Hammered dark forged iron receiver, trigger guard, prod bands and broadhead."""
    rows, cols = _slices("metal")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    base = _rgb(appearance, "metal")
    hammer = _noise(rng, max(h, w), 12)[:h, :w]
    fine = _noise(rng, max(h, w), 4)[:h, :w]
    wear = np.clip((hammer - 0.55) * 2.2, 0.0, 1.0)
    out = base[None, None, :] * (0.76 + 0.45 * hammer[..., None]) * (0.94 + 0.10 * fine[..., None])
    out = out + wear[..., None] * 0.06
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.32 * hammer + 0.14 * fine
    rough[rows, cols] = np.clip(0.46 - 0.18 * wear + 0.08 * fine, 0.22, 0.62)
    metal[rows, cols] = 0.84


def _fiber(appearance, rng, color, height, rough, metal):
    """Braided golden-tan plant-fiber bowstring."""
    rows, cols = _slices("fiber")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(appearance, "fiber")
    twist = 0.5 + 0.5 * np.sin((u * 0.6 + v * 0.9))
    fine = _noise(rng, max(h, w), 5)[:h, :w]
    out = base[None, None, :] * (0.72 + 0.38 * twist[..., None]) * (0.90 + 0.16 * fine[..., None])
    color[rows, cols] = out
    height[rows, cols] = 0.45 * twist + 0.15 * fine
    rough[rows, cols] = 0.88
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

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    # Keep albedo at 512 px for crisp Tupi carvings; downsample height/rough/metal to 256 px
    # so the equipment GLB stays well within the 384 KiB ART-010 budget.
    height_half = height.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm = np.ones((half, half, 3))
    orm[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 2] = metal.reshape(half, 2, half, 2).mean(axis=(1, 3))
    return rgba(color), rgba(_normal(height_half)), rgba(orm)
