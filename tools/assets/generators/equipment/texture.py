"""The saddle's texture atlas, painted with numpy (AF07, ART-009).

One 256 px atlas holds four regions (saddle.REGIONS): a woven blanket with
a stepped-diamond band of original Tupi-inspired geometry, tooled leather for
the seat and horn, stitched straps and bone-pale stirrups. A height field
drawn alongside gives the tangent-space normal map; roughness goes to ORM.
Images are linear floats with rows bottom-up, as Blender stores them.
"""

import numpy as np

from generators.sculpt.bake import linear

from .saddle import REGIONS

SIZE = 256
NORMAL_STRENGTH = 2.2


def _rgb(appearance, key):
    return np.array([linear(appearance[f"{key}_{channel}"]) for channel in ("r", "g", "b")])


def _noise(rng, size, scale):
    """Smooth value noise in [0, 1] at roughly `scale` pixels per cell."""
    cells = max(2, size // scale)
    grid = rng.random((cells + 1, cells + 1))
    t = np.linspace(0.0, cells, size, endpoint=False)
    i = t.astype(int)
    f = t - i
    f = f * f * (3 - 2 * f)
    rows = grid[i][:, i] * (1 - f)[None, :] + grid[i][:, i + 1] * f[None, :]
    rows_next = grid[i + 1][:, i] * (1 - f)[None, :] + grid[i + 1][:, i + 1] * f[None, :]
    return rows * (1 - f)[:, None] + rows_next * f[:, None]


def _region_slices(name):
    u0, v0, u1, v1 = REGIONS[name]
    return slice(int(v0 * SIZE), int(v1 * SIZE)), slice(int(u0 * SIZE), int(u1 * SIZE))


def _blanket(appearance, rng, color, height, rough):
    """Hem band, a zigzag line and a row of stepped diamonds on each flank.

    u runs across the back from the left hem (0) over the top (0.5) to the
    right hem (1); v runs along the back. The motif is mirrored per flank.
    """
    rows, cols = _region_slices("blanket")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base, band, dark = _rgb(appearance, "blanket"), _rgb(appearance, "pattern"), _rgb(appearance, "pattern_dark")
    out = np.broadcast_to(base, (h, w, 3)).copy()
    # Distance from the nearer hem, in pixels.
    hem = np.minimum(u, w - 1 - u).astype(float)
    out[hem < 9] = band
    out[(hem >= 9) & (hem < 12)] = dark
    # A zigzag line above the hem band.
    zig = 17 + 4 * np.abs(((v / 8.0) % 2.0) - 1.0) * 2 - 4
    out[np.abs(hem - zig) < 1.6] = dark
    # Stepped diamonds centered in the flank field, three along the length.
    period = h / 3.0
    along = np.abs(((v + period / 2) % period) - period / 2)
    middle = 38.0
    radius = np.floor(np.abs(hem - middle) / 4.0) * 4.0 + np.floor(along / 4.0) * 4.0
    diamond = radius < 22
    out[diamond] = band
    out[diamond & (radius >= 16)] = dark
    out[diamond & (radius < 6)] = dark
    # Threads: an over-under weave raises and darkens alternate 2 px cells.
    weave = (((u // 2) % 2) ^ ((v // 2) % 2)).astype(float)
    out *= (0.94 + 0.06 * weave)[..., None]
    out *= (0.96 + 0.06 * _noise(rng, max(h, w), 32)[:h, :w])[..., None]
    color[rows, cols] = out
    height[rows, cols] = 0.30 * weave + 0.2 * diamond
    rough[rows, cols] = 0.92


def _leather(appearance, rng, color, height, rough, name, key, stitch_lines):
    rows, cols = _region_slices(name)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    tone = _rgb(appearance, key)
    grain = _noise(rng, max(h, w), 6)[:h, :w]
    mottle = _noise(rng, max(h, w), 40)[:h, :w]
    out = tone[None, None, :] * (0.90 + 0.14 * mottle[..., None]) * (0.97 + 0.05 * grain[..., None])
    edge = np.minimum(np.minimum(u, w - 1 - u), np.minimum(v, h - 1 - v))
    out *= np.clip(0.75 + edge / 40.0, 0.75, 1.0)[..., None]
    stitches = np.zeros((h, w), bool)
    for line in stitch_lines:
        column = int(line * (w - 1))
        stitches |= (np.abs(u - column) <= 1) & ((v // 5) % 2 == 0)
    out[stitches] = _rgb(appearance, "blanket") * 0.85
    color[rows, cols] = out
    height[rows, cols] = 0.25 * grain - 0.5 * stitches
    rough[rows, cols] = 0.58 - 0.08 * mottle


def _stirrup(appearance, rng, color, height, rough):
    rows, cols = _region_slices("stirrup")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    tone = _rgb(appearance, "bone")
    streaks = _noise(rng, max(h, w), 10)[:h, :w]
    color[rows, cols] = tone[None, None, :] * (0.86 + 0.16 * streaks[..., None])
    height[rows, cols] = 0.2 * streaks
    rough[rows, cols] = 0.66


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
    rough = np.full((SIZE, SIZE), 0.6)
    _blanket(appearance, rng, color, height, rough)
    _leather(appearance, rng, color, height, rough, "seat", "leather", (0.06, 0.94))
    _leather(appearance, rng, color, height, rough, "strap", "strap", (0.15, 0.85))
    _stirrup(appearance, rng, color, height, rough)

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    orm = np.ones((half, half, 3))
    orm[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 2] = 0.0
    return rgba(color), rgba(_normal(height)), rgba(orm)
