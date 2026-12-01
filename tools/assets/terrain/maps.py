"""Pure numpy terrain map processing: color space, wrap-around filters, normal
and occlusion from height, layer stacking, deterministic PNG encoding and a
seam metric (docs/assets/TERRAIN-TEXTURES.md).

Every filter wraps at the tile edge, so a seamless height field stays
seamless after processing. Arrays are top-down rows (row 0 is the image top).
"""

import struct
import zlib

import numpy as np


def srgb_to_linear(value):
    value = np.asarray(value, dtype=np.float64)
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(value):
    value = np.clip(np.asarray(value, dtype=np.float64), 0.0, 1.0)
    return np.where(value <= 0.0031308, value * 12.92, 1.055 * value ** (1.0 / 2.4) - 0.055)


def hex_linear(code):
    """'#rrggbb' display color as a linear RGB tuple."""
    code = code.lstrip("#")
    srgb = [int(code[index:index + 2], 16) / 255.0 for index in (0, 2, 4)]
    return tuple(float(channel) for channel in srgb_to_linear(srgb))


def box_blur(field, radius):
    """Separable box blur with wrap-around edges (radius in pixels)."""
    if radius <= 0:
        return field.astype(np.float64)
    result = field.astype(np.float64)
    width = 2 * radius + 1
    for axis in (0, 1):
        total = np.zeros_like(result)
        for offset in range(-radius, radius + 1):
            total += np.roll(result, offset, axis=axis)
        result = total / width
    return result


def gaussian_like(field, radius):
    """Three wrapped box passes approximate a Gaussian of about `radius` pixels."""
    step = max(1, int(round(radius / 1.7)))
    result = field
    for _ in range(3):
        result = box_blur(result, step)
    return result


def normal_from_height(height_m, pixel_m):
    """Tangent-space normal, OpenGL convention: +X toward the image right
    (increasing column), +Y toward the image top (decreasing row), +Z out."""
    dx = (np.roll(height_m, -1, axis=1) - np.roll(height_m, 1, axis=1)) / (2.0 * pixel_m)
    # Rows grow downward, so the upward derivative flips the row difference.
    dy = (np.roll(height_m, 1, axis=0) - np.roll(height_m, -1, axis=0)) / (2.0 * pixel_m)
    normal = np.stack((-dx, -dy, np.ones_like(dx)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal


def occlusion_from_height(height, radii=(3, 9, 24), strength=2.6, floor=0.45):
    """Cavity occlusion: how far each texel sits below its surroundings."""
    occlusion = np.zeros_like(height, dtype=np.float64)
    for radius in radii:
        occlusion += np.clip(gaussian_like(height, radius) - height, 0.0, None)
    occlusion /= len(radii)
    return np.clip(1.0 - strength * occlusion, floor, 1.0)


def stack(layers):
    """Layer images stacked vertically, in the given order."""
    return np.concatenate(layers, axis=0)


def to_bytes(unit):
    return np.clip(np.rint(np.asarray(unit) * 255.0), 0, 255).astype(np.uint8)


def _filtered_rows(pixels, channels):
    """Choose the cheapest PNG filter per row (types 0-4)."""
    raw = pixels.astype(np.int16)
    left = np.zeros_like(raw)
    left[:, channels:] = raw[:, :-channels]
    up = np.zeros_like(raw)
    up[1:] = raw[:-1]
    upper_left = np.zeros_like(raw)
    upper_left[1:, channels:] = raw[:-1, :-channels]
    estimate = left + up - upper_left
    pa, pb, pc = np.abs(estimate - left), np.abs(estimate - up), np.abs(estimate - upper_left)
    paeth = np.where((pa <= pb) & (pa <= pc), left, np.where(pb <= pc, up, upper_left))
    candidates = np.stack((raw, raw - left, raw - up, raw - (left + up) // 2, raw - paeth)) % 256
    cost = np.abs(np.where(candidates > 127, candidates - 256, candidates)).sum(axis=2)
    choice = cost.argmin(axis=0)
    rows = candidates[choice, np.arange(raw.shape[0])].astype(np.uint8)
    return np.concatenate((choice.astype(np.uint8)[:, None], rows), axis=1)


def png_bytes(image):
    """Deterministic, maximally compressed 8-bit RGB or RGBA PNG (top-down rows)."""
    height, width, channels = image.shape
    if image.dtype != np.uint8 or channels not in (3, 4):
        raise ValueError("png_bytes expects uint8 RGB or RGBA")
    color_type = 2 if channels == 3 else 6
    filtered = _filtered_rows(image.reshape(height, width * channels), channels)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(filtered.tobytes(), 9)) + chunk(b"IEND", b""))


def seam_ratio(tile):
    """Mean step across the wrap edge over the mean step between interior
    neighbors, worst of both axes. Seamless tiles stay near 1."""
    tile = np.asarray(tile, dtype=np.float64)
    if tile.ndim == 2:
        tile = tile[..., None]
    ratios = []
    for axis in (0, 1):
        moved = np.moveaxis(tile, axis, 0)
        interior = np.abs(np.diff(moved, axis=0)).mean()
        across = np.abs(moved[0] - moved[-1]).mean()
        ratios.append(across / max(interior, 1e-9))
    return max(ratios)
