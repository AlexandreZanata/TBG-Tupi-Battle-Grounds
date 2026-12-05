"""Healed scars in the face frame (`raster.Surface.face`); +X is the body's left side.

A scar is a pale, slightly raised line or patch; the shader lightens the skin where the layer is 1.
"""

import numpy as np

from . import draw


def _cut(x, h, points, width, seed, stitches=False):
    """A healed cut: an uneven line, fading at both ends, optionally with suture marks across it."""
    wobble = 0.006 * (draw.noise(x, h, 0.05, seed) - 0.5)
    line = draw.polyline(x + wobble, h, points, width, soft=0.45, taper=(0.25, 0.35))
    if not stitches:
        return line
    (x0, h0), (x1, h1) = points[0], points[-1]
    length = np.hypot(x1 - x0, h1 - h0)
    across = (-(h1 - h0) / length, (x1 - x0) / length)
    marks = []
    for t in np.linspace(0.2, 0.8, 4):
        cx, ch = x0 + (x1 - x0) * t, h0 + (h1 - h0) * t
        a = (cx - across[0] * width * 2.6, ch - across[1] * width * 2.6)
        b = (cx + across[0] * width * 2.6, ch + across[1] * width * 2.6)
        marks.append(draw.polyline(x, h, (a, b), width * 0.45))
    return np.maximum(line, np.maximum.reduce(marks) * 0.8)


def _burn(x, h):
    shape = draw.ellipse(x, h, (-0.55, 7.18), (0.17, 0.22), soft=0.5)
    rough = draw.fbm(x, h, 0.08, 91)
    patch = draw.smooth(0.42, 0.55, shape * (0.55 + 0.6 * rough))
    return patch * (0.65 + 0.35 * draw.noise(x, h, 0.025, 92))


SCARS = {
    "cheek_slash": lambda x, h: _cut(x, h, ((0.53, 7.10), (0.41, 6.94), (0.30, 6.80)), 0.016, 81, stitches=True),
    "brow_cut": lambda x, h: _cut(x, h, ((0.395, 7.63), (0.37, 7.43)), 0.014, 82),
    "lip_scar": lambda x, h: _cut(x, h, ((-0.085, 6.77), (-0.11, 6.57)), 0.010, 83),
    "chin_nick": lambda x, h: _cut(x, h, ((0.05, 6.25), (0.13, 6.32)), 0.012, 84),
    "nose_bridge": lambda x, h: _cut(x, h, ((-0.11, 7.17), (0.0, 7.20), (0.11, 7.18)), 0.012, 85),
    "jaw_line": lambda x, h: _cut(x, h, ((-0.64, 6.66), (-0.52, 6.42), (-0.30, 6.24)), 0.016, 86),
    "forehead_claws": lambda x, h: np.maximum.reduce([
        _cut(x, h, ((0.36 + k * 0.075, 8.00 - k * 0.02), (0.06 + k * 0.075, 7.66 - k * 0.02)), 0.014, 87 + k)
        for k in (-1, 0, 1)]),
    "neck_scar": lambda x, h: _cut(x, h, ((0.12, 6.03), (0.34, 6.07), (0.55, 6.18)), 0.016, 88),
    "healed_burn": lambda x, h: _burn(x, h),
    "eye_line": lambda x, h: _cut(x, h, ((0.37, 7.64), (0.35, 7.40)), 0.012, 89)
    + _cut(x, h, ((0.335, 7.16), (0.32, 6.96)), 0.012, 90),
    "ear_notch": lambda x, h: draw.ellipse(x, h, (0.80, 7.56), (0.035, 0.05), soft=0.4) * 0.9,
    "raptor_cheek": lambda x, h: np.maximum.reduce([
        _cut(x, h, ((-0.60 + k * 0.06, 7.18 - k * 0.05), (-0.48 + k * 0.06, 7.02 - k * 0.05),
                    (-0.33 + k * 0.06, 6.92 - k * 0.05)), 0.013, 95 + k) for k in (0, 1, 2)]),
}


def scar(surface, scar_id):
    x, h, d = (surface.face[..., k] for k in range(3))
    front = surface.head & (np.abs(surface.theta) < 1.9)
    return np.clip(SCARS[scar_id](x, h), 0, 1) * front
