"""The raptor bone barding's texture atlas, painted with numpy (ECO05, ART-009).

One 256 px atlas holds three regions (barding.REGIONS): reinforced leather for the
caparisons with a tooled border and a band of original stepped-triangle geometry above the
hem, bone plates with growth lines, worn edges and drilled lacing holes, and a twisted cord.
A height field drawn alongside gives the tangent-space normal map; roughness goes to ORM.
Images are linear floats with rows bottom-up, as Blender stores them.
"""

import numpy as np

from .barding import REGIONS
from .texture import _noise, _normal, _rgb

SIZE = 256


def _slices(name):
    u0, v0, u1, v1 = REGIONS[name]
    return slice(int(v0 * SIZE), int(v1 * SIZE)), slice(int(u0 * SIZE), int(u1 * SIZE))


def _caparison(appearance, rng, color, height, rough):
    """u runs from the top (under the blanket) to the hem; v runs front to rear."""
    rows, cols = _slices("caparison")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    leather, tooling = _rgb(appearance, "leather"), _rgb(appearance, "tooling")
    pigment, dark = _rgb(appearance, "pigment"), _rgb(appearance, "pigment_dark")
    mottle = _noise(rng, max(h, w), 36)[:h, :w]
    grain = _noise(rng, max(h, w), 5)[:h, :w]
    out = leather[None, None, :] * (0.88 + 0.16 * mottle[..., None]) * (0.96 + 0.06 * grain[..., None])
    # A tooled border along the front, rear and hem edges.
    edge = np.minimum(np.minimum(v, h - 1 - v), w - 1 - u).astype(float)
    border = (edge >= 4) & (edge < 7)
    out[border] = tooling
    # Stepped triangles in a band above the hem: original geometry, pigment over leather.
    band = (u > w * 0.70) & (u < w * 0.86)
    period = 24.0
    phase = np.abs(((v % period) - period / 2)) / (period / 2)
    rise = (u - w * 0.70) / (w * 0.16)
    steps = np.floor(rise * 4.0) / 4.0
    tooth = band & (steps <= 1.0 - phase)
    out[tooth] = pigment
    out[band & (np.abs(steps - (1.0 - phase)) < 0.13)] = dark
    out[(u > w * 0.68) & (u <= w * 0.70)] = dark
    out[(u >= w * 0.86) & (u < w * 0.88)] = dark
    # Saddle-stitch lines inside the border.
    stitch = (np.abs(edge - 10) < 1.0) & ((np.maximum(u, v) // 4) % 2 == 0)
    out[stitch] = tooling * 1.6
    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.22 * grain - 0.45 * border - 0.4 * stitch + 0.18 * tooth
    rough[rows, cols] = 0.62 - 0.08 * mottle


def _plate(appearance, rng, color, height, rough):
    """One plate fills the region: ivory bone, darker worn rims, growth lines, lace holes."""
    rows, cols = _slices("plate")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    bone, rim = _rgb(appearance, "bone"), _rgb(appearance, "bone_edge")
    x, y = (u + 0.5) / w * 2 - 1, (v + 0.5) / h * 2 - 1
    radial = np.sqrt(x * x + y * y)
    streak = _noise(rng, max(h, w), 9)[:h, :w]
    growth = 0.5 + 0.5 * np.sin(radial * 26.0 + streak * 3.0)
    out = bone[None, None, :] * (0.86 + 0.10 * growth[..., None]) * (0.95 + 0.08 * streak[..., None])
    wear = np.clip((np.maximum(np.abs(x), np.abs(y)) - 0.72) / 0.28, 0.0, 1.0)
    out = out * (1 - wear[..., None]) + rim[None, None, :] * wear[..., None]
    # Two drilled holes near the top edge carry the lacing cord.
    holes = np.zeros((h, w), bool)
    for cx in (-0.45, 0.45):
        holes |= (x - cx) ** 2 + (y - 0.78) ** 2 < 0.012
    out[holes] = rim * 0.35
    color[rows, cols] = out
    height[rows, cols] = 0.35 * (1 - radial.clip(0, 1)) + 0.15 * growth - 0.9 * holes
    rough[rows, cols] = 0.55 + 0.15 * wear


def _lace(appearance, rng, color, height, rough):
    rows, cols = _slices("lace")
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    cord = _rgb(appearance, "cord")
    twist = 0.5 + 0.5 * np.sin((u + v) * 0.9)
    fiber = _noise(rng, max(h, w), 3)[:h, :w]
    color[rows, cols] = cord[None, None, :] * (0.75 + 0.30 * twist[..., None]) * (0.92 + 0.1 * fiber[..., None])
    height[rows, cols] = 0.5 * twist
    rough[rows, cols] = 0.8


def paint(appearance, seed):
    """Return (color, normal, orm) as RGBA float arrays, rows bottom-up."""
    rng = np.random.default_rng(seed)
    color = np.zeros((SIZE, SIZE, 3))
    height = np.zeros((SIZE, SIZE))
    rough = np.full((SIZE, SIZE), 0.6)
    _caparison(appearance, rng, color, height, rough)
    _plate(appearance, rng, color, height, rough)
    _lace(appearance, rng, color, height, rough)

    def rgba(rgb):
        return np.concatenate((rgb, np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = SIZE // 2
    orm = np.ones((half, half, 3))
    orm[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 2] = 0.0
    return rgba(color), rgba(_normal(height)), rgba(orm)
