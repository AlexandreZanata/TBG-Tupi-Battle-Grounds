"""Drawing primitives for overlay masks: soft strokes, blobs, dots and deterministic noise (no images)."""

import numpy as np


def smooth(edge0, edge1, value):
    t = np.clip((value - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def segment_distance(x, y, a, b):
    """Distance from (x, y) to segment a-b and the position t (0..1) along it."""
    ax, ay = a
    dx, dy = b[0] - ax, b[1] - ay
    length = max(dx * dx + dy * dy, 1e-12)
    t = np.clip(((x - ax) * dx + (y - ay) * dy) / length, 0, 1)
    return np.hypot(x - ax - t * dx, y - ay - t * dy), t


def polyline(x, y, points, width, soft=0.35, taper=(1.0, 1.0)):
    """A stroke of half-width `width` along a polyline; `taper` scales the width at its two ends."""
    points = np.asarray(points, dtype=float)
    lengths = np.hypot(*np.diff(points, axis=0).T)
    total = max(lengths.sum(), 1e-9)
    start = np.concatenate(([0.0], np.cumsum(lengths)))[:-1] / total
    best = np.full(np.shape(x), np.inf)
    along = np.zeros(np.shape(x))
    for (a, b), s0, span in zip(zip(points[:-1], points[1:]), start, lengths / total):
        distance, t = segment_distance(x, y, a, b)
        closer = distance < best
        best = np.where(closer, distance, best)
        along = np.where(closer, s0 + t * span, along)
    half = width * (taper[0] + (taper[1] - taper[0]) * along)
    return 1 - smooth(half * (1 - soft), half * (1 + soft) + 1e-9, best)


def ellipse(x, y, center, radii, soft=0.3, angle=0.0):
    dx, dy = x - center[0], y - center[1]
    c, s = np.cos(angle), np.sin(angle)
    u, v = (dx * c + dy * s) / radii[0], (-dx * s + dy * c) / radii[1]
    r = np.hypot(u, v)
    return 1 - smooth(1 - soft, 1 + soft, r)


def _hash(ix, iy, seed):
    value = np.sin(ix * 127.1 + iy * 311.7 + seed * 74.7) * 43758.5453
    return value - np.floor(value)


def noise(x, y, scale, seed=0):
    """Smooth value noise in 0..1 with feature size `scale` (same units as x and y)."""
    gx, gy = x / scale, y / scale
    ix, iy = np.floor(gx), np.floor(gy)
    fx, fy = gx - ix, gy - iy
    ux, uy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = _hash(ix, iy, seed), _hash(ix + 1, iy, seed)
    c, d = _hash(ix, iy + 1, seed), _hash(ix + 1, iy + 1, seed)
    return a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy


def fbm(x, y, scale, seed=0, octaves=3):
    total, amplitude, norm = 0.0, 1.0, 0.0
    for octave in range(octaves):
        total = total + amplitude * noise(x, y, scale / 2 ** octave, seed + octave * 13)
        norm += amplitude
        amplitude *= 0.5
    return total / norm


def dots(x, y, cell, radius, density, seed=0, jitter=0.8):
    """Round dots on a jittered grid: each cell holds one dot with probability `density` (array or scalar)."""
    gx, gy = x / cell, y / cell
    best = np.zeros(np.shape(x))
    for ox in (-1, 0, 1):
        for oy in (-1, 0, 1):
            ix, iy = np.floor(gx) + ox, np.floor(gy) + oy
            px = ix + 0.5 + (_hash(ix, iy, seed) - 0.5) * jitter
            py = iy + 0.5 + (_hash(ix, iy, seed + 1) - 0.5) * jitter
            size = radius * (0.6 + 0.8 * _hash(ix, iy, seed + 2)) / cell
            keep = _hash(ix, iy, seed + 3) < density
            strength = 0.55 + 0.45 * _hash(ix, iy, seed + 4)
            value = (1 - smooth(size * 0.5, size, np.hypot(gx - px, gy - py))) * keep * strength
            best = np.maximum(best, value)
    return best


def streaks(x, y, angle, length, width, seed=0):
    """Fine hair-like streak texture along `angle` (radians), in 0..1."""
    c, s = np.cos(angle), np.sin(angle)
    along, across = x * c + y * s, -x * s + y * c
    return noise(along, across * (length / width), length, seed)
