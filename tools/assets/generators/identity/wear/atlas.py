"""Pack a wear module's parts into one square atlas by texture area and map part-local UVs into it.

Each part asks for a texture domain in metres; one texel density is chosen for the whole module so the
shelf packing fits, and every rectangle keeps a gutter that the painter's bleed fills.
"""

import numpy as np

MIN_TEXELS = 6


def _shelves(sizes, edge, padding):
    """Shelf-pack (w, h) texel sizes into an `edge` square; (x, y) per size, or None if they do not fit."""
    order = sorted(range(len(sizes)), key=lambda i: (-sizes[i][1], -sizes[i][0]))
    spots = [None] * len(sizes)
    x = y = shelf = 0
    for i in order:
        w, h = sizes[i][0] + 2 * padding, sizes[i][1] + 2 * padding
        if w > edge:
            return None
        if x + w > edge:
            x, y, shelf = 0, y + shelf, 0
        if y + h > edge:
            return None
        spots[i] = (x + padding, y + padding)
        x += w
        shelf = max(shelf, h)
    return spots


def pack(parts, edge, padding):
    """Set `part.rect` (normalized u0, v0, u1, v1) for every part, largest density that fits."""
    low, high = 1.0, 20000.0
    best = None
    for _ in range(30):
        density = (low + high) / 2
        sizes = [(max(MIN_TEXELS, int(part.size[0] * density)), max(MIN_TEXELS, int(part.size[1] * density)))
                 for part in parts]
        spots = _shelves(sizes, edge, padding)
        if spots is None:
            high = density
        else:
            low, best = density, (sizes, spots)
    if best is None:
        raise ValueError(f"{len(parts)} parts do not fit a {edge} px atlas")
    sizes, spots = best
    for part, (w, h), (x, y) in zip(parts, sizes, spots):
        part.rect = (x / edge, y / edge, (x + w) / edge, (y + h) / edge)
    return low


def to_atlas(part, u, v, edge):
    """Part-local (u, v) in [0, 1] -> atlas UV, inset half a texel inside the part's rectangle."""
    u0, v0, u1, v1 = part.rect
    inset = 0.5 / edge
    return (u0 + inset + np.clip(u, 0, 1) * (u1 - u0 - 2 * inset),
            v0 + inset + np.clip(v, 0, 1) * (v1 - v0 - 2 * inset))


def face_uvs(m, edge):
    """Atlas UVs of every face corner of a packed mesh."""
    out = []
    for uv, part in zip(m.face_uv, m.face_part):
        out.append([tuple(map(float, to_atlas(m.parts[part], u, v, edge))) for u, v in uv])
    return out
