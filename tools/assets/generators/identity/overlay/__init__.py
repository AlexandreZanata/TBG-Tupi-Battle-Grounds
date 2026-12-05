"""The overlay layer strip `layers.png` of the canonical human (ART-016): every mask in `TEXCOORD_1`.

Layers are 8-bit grey squares stacked top to bottom. Every catalog key the client asks for resolves to a
layer index; hair styles that grow geometry share the `scalp.hairline` shadow under their module.
"""

import struct
import zlib

import numpy as np

from generators import identity_family

from . import face_marks, paints, scars, tattoos
from .. import overlay_uv
from .raster import SIZE, Surface

SCALP_LAYERS = ("shaved", "buzz", "hairline")
# Geometry styles whose scalp shadow is not the plain hairline: shaved sides read as a buzz under the braid.
SCALP_SHADOW = {"shaved_sides_braid": "scalp.buzz"}


def _catalog_ids(key):
    return [item["id"] for item in identity_family.catalog()[key] if item["id"] != "none"]


def plan():
    """(layer id, painter) in strip order."""
    layers = [(f"brow.{style}", lambda s, style=style: face_marks.brow(s, style))
              for style in _catalog_ids("brow_styles")]
    regions = {}

    def stubble(surface, style):
        if not regions:
            regions.update(face_marks.stubble_regions(surface))
        return face_marks.stubble(surface, *regions[style])

    layers += [(f"stubble.{style}", lambda s, style=style: stubble(s, style)) for style in _catalog_ids("beard_styles")]
    layers += [(f"scalp.{kind}", lambda s, kind=kind: face_marks.scalp(s, kind)) for kind in SCALP_LAYERS]
    layers += [("freckles", face_marks.freckles), ("wrinkles", face_marks.wrinkles)]
    layers += [(f"scar.{scar}", lambda s, scar=scar: scars.scar(s, scar)) for scar in _catalog_ids("scars")]
    patterns = []
    for item in identity_family.catalog()["paints"]:
        if item.get("pattern") and item["pattern"] not in patterns:
            patterns.append(item["pattern"])
    layers += [(f"paint.{pattern}", lambda s, pattern=pattern: paints.paint(s, pattern)) for pattern in patterns]
    layers += [(f"tattoo.{tattoo}", lambda s, tattoo=tattoo: tattoos.tattoo(s, tattoo))
               for tattoo in _catalog_ids("tattoos")]
    return layers


def aliases(ids):
    """Sidecar (id, index) pairs: every layer, and each geometry hair style on the hairline shadow."""
    index = {layer: number for number, layer in enumerate(ids)}
    pairs = list(index.items())
    for style in identity_family.hair_styles():
        if style not in SCALP_LAYERS:
            pairs.append((f"scalp.{style}", index[SCALP_SHADOW.get(style, "scalp.hairline")]))
    return pairs


def grey_png(rows):
    """Deterministic 8-bit greyscale PNG of a top-down uint8 array."""
    height, width = rows.shape
    raw = np.hstack((np.zeros((height, 1), dtype=np.uint8), rows)).tobytes()

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def build(lod, matches, model):
    """(layers.png bytes, sidecar layer pairs) for the canonical LOD 0."""
    surface = Surface(lod, matches, model)
    squares, ids = [], []
    for layer, painter in plan():
        value = np.clip(painter(surface), 0, 1)
        # The reserved rows hold the texel every unpainted part of the body samples: never paint them.
        value[SIZE - overlay_uv.DEAD_ROWS:, SIZE // 2:] = 0
        squares.append(np.rint(value * 255).astype(np.uint8))
        ids.append(layer)
    return grey_png(np.concatenate(squares)), aliases(ids)
