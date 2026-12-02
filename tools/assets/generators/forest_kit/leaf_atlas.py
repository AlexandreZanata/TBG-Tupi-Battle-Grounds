"""Bake overlapping broadleaf silhouettes and raised midribs into the canopy trim."""

import numpy as np


def _spray(u, v, columns, rows, offset):
    row = np.floor(v * rows + offset)
    col = np.floor(u * columns + row * 0.45 + offset)
    x = (u * columns + row * 0.45 + offset) % 1.0 - 0.5
    y = (v * rows + offset) % 1.0 - 0.5
    seed = np.sin(col * 14.3 + row * 7.1 + offset * 9.7)
    x += 0.07 * np.sin(row * 2.7 + col)
    angle = 0.5 * seed + offset - 0.4
    along = x * np.cos(angle) + y * np.sin(angle)
    across = y * np.cos(angle) - x * np.sin(angle)
    width = 0.41 + 0.045 * seed
    lens = 1.0 - (np.abs(along) / 0.57) ** 1.6 - (np.abs(across) / width) ** 1.7
    rib = np.exp(-np.abs(across - 0.075 * along) * 33.0)
    return lens, seed, rib


def canopy(x, y):
    """Retain small gaps between overlapping blades with one coverage channel."""
    u, v = x / 0.34, y / 0.50
    top, choice, rib = _spray(u, v, 12, 10, 0.10)
    lower, other, secondary = _spray(u, v, 10, 12, 0.68)
    cover = np.clip(0.5 + 4.5 * np.maximum(top, lower), 0.0, 1.0)
    raised = top > 0.0
    shade = np.where(raised, 0.65 + 0.20 * choice, 0.24 + 0.16 * other)
    relief = np.where(raised, 0.20 + 0.20 * np.maximum(top, 0) + rib * 0.13,
                      0.06 + 0.12 * np.maximum(lower, 0) + secondary * 0.06)
    return cover, shade, relief
