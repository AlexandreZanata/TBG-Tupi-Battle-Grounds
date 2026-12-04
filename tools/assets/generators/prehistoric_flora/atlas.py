"""Family atlases: named tiles on one painted canvas, with per-tile alpha envelopes for cards.

A family paints one atlas design (fixed family seed) shared by all its variants; a variant
only changes the tint applied when the maps are finished.
"""

import numpy as np

from .canvas import Canvas
from .textures import cutout_maps


class Tile:
    """One atlas cell: UV box plus the painted silhouette width per card row."""

    def __init__(self, name, box):
        self.name = name
        self.box = box
        self._alpha = None
        self._cache = {}

    @property
    def base(self):
        u0, v0, u1, _ = self.box
        return ((u0 + u1) * 0.5, v0)

    @property
    def length(self):
        return self.box[3] - self.box[1]

    @property
    def width(self):
        return self.box[2] - self.box[0]

    @property
    def aspect(self):
        """Half width of a card per metre of card length that maps this tile undistorted."""
        return self.width / self.length * 0.5

    def bind(self, alpha):
        n = alpha.shape[0]
        u0, v0, u1, v1 = self.box
        self._alpha = alpha[int(v0 * n):max(int(v1 * n), int(v0 * n) + 1), int(u0 * n):max(int(u1 * n), int(u0 * n) + 1)]
        self._cache = {}

    def envelope(self, rows):
        """Half-width fraction at each of `rows + 1` vertex rows that contains the painted alpha."""
        if rows in self._cache:
            return self._cache[rows]
        if self._alpha is None:
            return [1.0] * (rows + 1)
        height, width = self._alpha.shape
        centre = (width - 1) * 0.5
        cols = np.abs(np.arange(width) - centre) / max(centre, 1.0)
        per_row = np.where(self._alpha > 0.25, cols[None, :], 0.0).max(axis=1)
        bands = []
        for j in range(rows):
            lo = max(0, int(j / rows * height) - 2)
            hi = min(height, int((j + 1) / rows * height) + 2)
            bands.append(float(per_row[lo:hi].max()) if hi > lo else 0.0)
        env = []
        for j in range(rows + 1):
            near = [bands[k] for k in (j - 1, j) if 0 <= k < rows]
            env.append(min(1.0, max(0.06, max(near) * 1.04 + 0.02)))
        if rows == 1:
            env = [min(1.0, max(bands) * 1.04 + 0.02)] * 2
        self._cache[rows] = env
        return env


class Atlas:
    """Canvas plus the tiles painted on it."""

    def __init__(self, size, seed):
        self.canvas = Canvas(size, np.random.default_rng(seed))
        self.tiles = {}

    def tile(self, name, u0, v0, u1, v1):
        self.tiles[name] = Tile(name, (u0, v0, u1, v1))
        return self.tiles[name]

    def finish(self, tint, **options):
        for tile in self.tiles.values():
            tile.bind(self.canvas.alpha)
        return cutout_maps(self.canvas, tint, **options)
