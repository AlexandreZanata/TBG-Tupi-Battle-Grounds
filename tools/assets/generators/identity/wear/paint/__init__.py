"""Paint a packed wear atlas: each part's painter fills colour, alpha, relief, roughness, metalness and the
dye mask inside its rectangle; gutters are bled and the relief becomes a tangent-space normal map.

Colours are display (sRGB) values, rows run bottom-up like Blender's pixel arrays, relief is in metres.
The dye mask goes to the metallic-roughness texture's R channel (ART-017), roughness to G, metal to B.
"""

import zlib

import numpy as np

from . import cloth, fibre, hard, leather
from .noise import Noise

PAINTERS = {**cloth.PAINTERS, **leather.PAINTERS, **hard.PAINTERS, **fibre.PAINTERS}
# Relief reads stronger than physical millimetres at game distance.
NORMAL_GAIN = 2.0


class Region:
    """One part's rectangle with part-local coordinates and writable views of the canvas."""

    def __init__(self, canvas, part, seed):
        edge = canvas.edge
        u0, v0, u1, v1 = part.rect
        c0, c1 = int(round(u0 * edge)), int(round(u1 * edge))
        r0, r1 = int(round(v0 * edge)), int(round(v1 * edge))
        self.rows, self.cols = slice(r0, r1), slice(c0, c1)
        inset = 0.5 / edge
        cu = (np.arange(c0, c1) + 0.5) / edge
        cv = (np.arange(r0, r1) + 0.5) / edge
        lu = np.clip((cu - u0 - inset) / max(u1 - u0 - 2 * inset, 1e-9), 0, 1)
        lv = np.clip((cv - v0 - inset) / max(v1 - v0 - 2 * inset, 1e-9), 0, 1)
        self.v, self.u = np.meshgrid(lv, lu, indexing="ij")
        self.size = part.size
        self.x, self.y = self.u * part.size[0], self.v * part.size[1]
        self.texel = (part.size[0] / max(c1 - c0, 1), part.size[1] / max(r1 - r0, 1))
        self.params = part.params
        self.part = part
        self.noise = Noise(seed + zlib.crc32(part.name.encode()) % 100000)
        self.color = canvas.color[self.rows, self.cols]
        self.alpha = canvas.alpha[self.rows, self.cols]
        self.height = canvas.height[self.rows, self.cols]
        self.rough = canvas.rough[self.rows, self.cols]
        self.metal = canvas.metal[self.rows, self.cols]
        self.dye = canvas.dye[self.rows, self.cols]
        canvas.filled[self.rows, self.cols] = True
        self.dye[...] = 1.0 if part.dye else 0.0

    def param(self, key, default=None):
        return self.params.get(key, default)

    def shape(self):
        return self.u.shape


class Canvas:
    def __init__(self, edge):
        self.edge = edge
        self.color = np.zeros((edge, edge, 3))
        self.alpha = np.ones((edge, edge))
        self.height = np.zeros((edge, edge))
        self.rough = np.full((edge, edge), 0.8)
        self.metal = np.zeros((edge, edge))
        self.dye = np.zeros((edge, edge))
        self.normal = np.zeros((edge, edge, 3))
        self.normal[..., 2] = 1.0
        self.filled = np.zeros((edge, edge), dtype=bool)


def _normals(canvas, region):
    height = canvas.height[region.rows, region.cols]
    if height.size < 4:
        return
    gy, gx = np.gradient(height)
    gx = gx / region.texel[0] * NORMAL_GAIN
    gy = gy / region.texel[1] * NORMAL_GAIN
    normal = np.stack((-gx, -gy, np.ones_like(height)), axis=-1)
    canvas.normal[region.rows, region.cols] = normal / np.linalg.norm(normal, axis=-1, keepdims=True)


def _bleed(canvas, steps):
    """Grow painted texels into the gutters so mipmaps and filtering never sample black."""
    arrays = [canvas.color, canvas.normal]
    scalars = [canvas.alpha, canvas.rough, canvas.metal, canvas.dye]
    filled = canvas.filled.copy()
    for _ in range(steps):
        grow = ~filled
        if not grow.any():
            break
        for shift in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            source = np.roll(filled, shift, axis=(0, 1))
            take = grow & source
            if not take.any():
                continue
            for array in arrays + scalars:
                array[take] = np.roll(array, shift, axis=(0, 1))[take]
            filled = filled | take
            grow = ~filled


def paint(mesh, edge, seed, dyeable=True):
    canvas = Canvas(edge)
    for part in mesh.parts:
        region = Region(canvas, part, seed)
        PAINTERS[part.kind](region)
        _normals(canvas, region)
    if not dyeable:
        canvas.dye[...] = 0.0
    _bleed(canvas, 24)
    return canvas


def maps(canvas, factor=1, normal_factor=None):
    """RGBA float arrays (rows bottom-up) of the colour (alpha in A), metallic-roughness and normal maps,
    box-filtered by `factor` (the normal map by `normal_factor`, default the same)."""
    def down(array, by=factor):
        if by == 1:
            return array
        edge = array.shape[0] // by
        return array.reshape(edge, by, edge, by, -1).mean(axis=(1, 3))

    ones = np.ones(canvas.alpha.shape + (1,))
    color = np.concatenate((np.clip(canvas.color, 0, 1), canvas.alpha[..., None]), axis=-1)
    mr = np.stack((canvas.dye, canvas.rough, canvas.metal), axis=-1)
    normal = canvas.normal * 0.5 + 0.5
    return {"color": down(color), "mr": down(np.concatenate((np.clip(mr, 0, 1), ones), axis=-1)),
            "normal": down(np.concatenate((normal, ones), axis=-1), normal_factor or factor)}
