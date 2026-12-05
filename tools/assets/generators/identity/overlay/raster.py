"""Surface attributes of the canonical LOD 0 rasterized into the `TEXCOORD_1` overlay square.

Each texel learns the reference-space point it shows and, on the head and neck, its face coordinate:
the survivor head's source frame (hm08 decimetres: `X` toward the body's left, `H` up, `D` forward),
exact on the head patch and inverted from the closed-form fit (`survivor.head.fit`) on the neck below
it. Gaps between charts take their nearest texel so filtering never reads an undefined attribute; where
charts overlap (the mouth's inside under the cheek, the head's skirt inside the neck) the outermost surface wins.
"""

import numpy as np

from .. import overlay_uv

SIZE = overlay_uv.LAYER_SIZE
EYE_H, EYE_Z = 7.28415, 1.656
# Depth of the body's vertical axis (reference metres): overlapping texels keep the point farthest from it.
AXIS_Y = 0.01


def face_coordinates(points):
    """Approximate inverse of the neutral `survivor.head.fit` for any reference point."""
    x, y, z = points.T
    h = EYE_H + (z - EYE_Z) / np.where(z < EYE_Z, 0.098, 0.0785)
    return np.stack((x / 0.094, h, 0.37 - y / 0.091), axis=1)


def _outer(points):
    """How far out a surface point lies: its distance from the body's vertical axis."""
    return np.hypot(points[..., 0], points[..., 1] - AXIS_Y)


def _triangle(uv, values, out, filled, depth):
    low = np.maximum(np.floor(uv.min(axis=0) - 0.5).astype(int), 0)
    high = np.minimum(np.ceil(uv.max(axis=0) + 0.5).astype(int), SIZE - 1)
    if np.any(high < low):
        return
    xs, ys = np.meshgrid(np.arange(low[0], high[0] + 1) + 0.5, np.arange(low[1], high[1] + 1) + 0.5)
    a, b, c = uv
    denom = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
    if abs(denom) < 1e-12:
        return
    w0 = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / denom
    w1 = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / denom
    w2 = 1 - w0 - w1
    inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
    if not inside.any():
        return
    rows, cols = (ys[inside] - 0.5).astype(int), (xs[inside] - 0.5).astype(int)
    weights = np.stack((w0[inside], w1[inside], w2[inside]), axis=1)
    texels = weights @ values
    # Hidden parts share chart space with the skin over them (the mouth's inside with the cheek, the head's
    # skirt with the neck): the visible, outermost surface keeps the texel whatever the drawing order.
    outer = _outer(texels)
    keep = ~filled[rows, cols] | (outer >= depth[rows, cols])
    rows, cols = rows[keep], cols[keep]
    out[rows, cols] = texels[keep]
    depth[rows, cols] = outer[keep]
    filled[rows, cols] = True


def _dilate(values, filled, steps=12):
    for _ in range(steps):
        if filled.all():
            break
        grown = filled.copy()
        result = values.copy()
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            shifted = np.roll(np.roll(filled, dr, axis=0), dc, axis=1)
            take = shifted & ~grown
            result[take] = np.roll(np.roll(values, dr, axis=0), dc, axis=1)[take]
            grown |= take
        values, filled = result, grown
    return values


class Surface:
    """Per-texel `point` (reference metres), `face` (source frame) and `covered` of the overlay square."""

    def __init__(self, lod, matches, model):
        uv = lod.arrays["texcoord_1"] * SIZE
        face = face_coordinates(lod.points)
        face[matches.head] = model.points[matches.head_model]
        attributes = np.hstack((lod.points, face))
        values = np.zeros((SIZE, SIZE, 6))
        filled = np.zeros((SIZE, SIZE), dtype=bool)
        depth = np.zeros((SIZE, SIZE))
        dead = np.array(overlay_uv.DEAD) * SIZE
        for triangle in lod.triangles:
            corners = uv[triangle]
            if np.abs(corners - dead).max() < 1.0:
                continue
            _triangle(corners, attributes[triangle], values, filled, depth)
        self.covered = filled
        values = _dilate(values, filled)
        self.point = values[..., :3]
        self.face = values[..., 3:]
        self.theta = overlay_uv.head_angle(self.point[..., 0], self.point[..., 1])
        self.head = np.zeros((SIZE, SIZE), dtype=bool)
        self.head[: SIZE // 2] = True
