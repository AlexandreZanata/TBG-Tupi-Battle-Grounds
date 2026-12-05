"""Deterministic procedural noise for the wear painters: lattice value noise, fractal sums and cells.

Coordinates are in lattice units (a painter divides metres by its feature size). Everything is numpy and
seeded, so the same recipe paints the same bytes.
"""

import numpy as np

TABLE = 256


class Noise:
    def __init__(self, seed):
        rng = np.random.default_rng(seed)
        self.table = rng.random((TABLE, TABLE))
        self.jitter = rng.random((TABLE, TABLE, 2))
        self.ids = rng.random((TABLE, TABLE))

    def value(self, x, y):
        """Smooth value noise in [0, 1]."""
        x, y = np.asarray(x, dtype=float), np.asarray(y, dtype=float)
        xi, yi = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
        fx, fy = x - xi, y - yi
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        t = self.table
        a = t[yi % TABLE, xi % TABLE]
        b = t[yi % TABLE, (xi + 1) % TABLE]
        c = t[(yi + 1) % TABLE, xi % TABLE]
        d = t[(yi + 1) % TABLE, (xi + 1) % TABLE]
        return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy

    def fbm(self, x, y, octaves=4, gain=0.5):
        """Fractal sum normalized to [0, 1]."""
        total, amplitude, weight = 0.0, 1.0, 0.0
        for octave in range(octaves):
            scale = 2.0 ** octave
            total = total + self.value(x * scale + 17.3 * octave, y * scale - 9.1 * octave) * amplitude
            weight += amplitude
            amplitude *= gain
        return total / weight

    def cells(self, x, y, jitter=0.85):
        """Worley cells: (distance to the nearest feature, to the second, a [0, 1] id of the nearest cell)."""
        x, y = np.asarray(x, dtype=float), np.asarray(y, dtype=float)
        xi, yi = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
        first = np.full(x.shape, 9.0)
        second = np.full(x.shape, 9.0)
        ident = np.zeros(x.shape)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                cx, cy = xi + dx, yi + dy
                jitter_xy = self.jitter[cy % TABLE, cx % TABLE]
                px = cx + 0.5 + (jitter_xy[..., 0] - 0.5) * jitter
                py = cy + 0.5 + (jitter_xy[..., 1] - 0.5) * jitter
                distance = np.hypot(x - px, y - py)
                closer = distance < first
                second = np.where(closer, first, np.minimum(second, distance))
                ident = np.where(closer, self.ids[cy % TABLE, cx % TABLE], ident)
                first = np.where(closer, distance, first)
        return first, second, ident


def smoothstep(edge0, edge1, x):
    t = np.clip((np.asarray(x, dtype=float) - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def band(x, centre, half_width, soft=0.0):
    """1 inside |x - centre| < half_width, with an optional soft edge."""
    distance = np.abs(np.asarray(x, dtype=float) - centre)
    if soft <= 0:
        return (distance < half_width).astype(float)
    return 1.0 - smoothstep(half_width - soft, half_width + soft, distance)
