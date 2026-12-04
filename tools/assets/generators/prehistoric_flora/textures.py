"""Turn painted layers into glTF maps: RGBA cutout atlas or tileable bark, normal, packed ORM.

Also downsizes maps for far LODs (box filter, alpha rescaled so the area above the cutout
threshold is preserved) and embeds them as deterministic PNG images in Blender.
"""

import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from .canvas import blur

CUTOFF = 0.45


def normal_from_height(height, strength):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * strength
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * strength
    normal = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal * 0.5 + 0.5


def bleed(rgb, mask):
    """Push-pull fill of transparent texels with nearby pigment so mips never darken edges."""
    weight = mask.astype(np.float32)
    levels = [(rgb * weight[..., None], weight)]
    while levels[-1][1].shape[0] > 4:
        c, w = levels[-1]
        n = c.shape[0] // 2
        levels.append((c.reshape(n, 2, n, 2, 3).sum(axis=(1, 3)), w.reshape(n, 2, n, 2).sum(axis=(1, 3))))
    c, w = levels[-1]
    fill = c / np.maximum(w, 1e-6)[..., None]
    if (w <= 0).all():
        fill[:] = rgb.mean(axis=(0, 1))
    for c, w in reversed(levels[:-1]):
        up = np.repeat(np.repeat(fill, 2, axis=0), 2, axis=1)
        own = c / np.maximum(w, 1e-6)[..., None]
        fill = np.where((w > 0)[..., None], own, up)
    return np.where(mask[..., None], rgb, fill)


def cutout_maps(canvas, tint, normal_strength=140.0, ao_floor=0.5, ao_gain=9.0, color_ao=0.32):
    """Finish a foliage canvas: RGBA colour (bled), tangent normal and ORM (AO, roughness, 0)."""
    alpha = np.clip(canvas.alpha, 0.0, 1.0)
    inside = alpha > 0.02
    height = np.where(inside, canvas.height - canvas.height[inside].min() if inside.any() else 0.0, 0.0)
    cavity = np.clip((blur(height, 2) - height) * ao_gain * 40.0, 0.0, 1.0)
    shadow = np.clip((blur(height, 8) - height) * ao_gain * 12.0, 0.0, 1.0)
    ao = np.clip(1.0 - 0.6 * cavity - 0.5 * shadow, ao_floor, 1.0)
    rgb = canvas.rgb * ((1.0 - color_ao) + color_ao * ao)[..., None]
    rgb = np.clip(rgb * np.asarray(tint, np.float32)[None, None, :], 0.0, 1.0)
    rgb = bleed(rgb, alpha > 0.5)
    color = np.concatenate((rgb, alpha[..., None]), axis=-1)
    normal = normal_from_height(height, normal_strength * canvas.n / 1024.0)
    normal[~inside] = (0.5, 0.5, 1.0)
    orm = np.stack((ao, np.clip(canvas.rough, 0.55, 0.8), np.zeros_like(ao)), axis=-1)
    return {"color": color.astype(np.float32), "normal": normal.astype(np.float32), "orm": orm.astype(np.float32)}


def bark_maps(height, rgb, rough, tint=(1.0, 1.0, 1.0), normal_strength=6.0, ao_floor=0.55, color_ao=0.3):
    """Finish a tileable bark: opaque colour, normal and ORM with moderate cavity occlusion."""
    size = height.shape[0]
    h = height - height.min()
    cavity = np.clip((blur(h, max(1, size // 256)) - h) * 14.0, 0.0, 1.0)
    broad = np.clip((blur(h, max(2, size // 64)) - h) * 5.0, 0.0, 1.0)
    ao = np.clip(1.0 - 0.55 * cavity - 0.35 * broad, ao_floor, 1.0)
    col = rgb * ((1.0 - color_ao) + color_ao * ao)[..., None]
    col = np.clip(col * np.asarray(tint, np.float32)[None, None, :], 0.0, 1.0)
    normal = normal_from_height(h, normal_strength * size / 1024.0)
    orm = np.stack((ao, np.clip(rough, 0.45, 0.95), np.zeros_like(ao)), axis=-1)
    return {"color": col.astype(np.float32), "normal": normal.astype(np.float32), "orm": orm.astype(np.float32)}


def _coverage_gain(alpha, target):
    low, high = 0.5, 4.0
    for _ in range(24):
        mid = (low + high) * 0.5
        if (np.clip(alpha * mid, 0, 1) > CUTOFF).mean() < target:
            low = mid
        else:
            high = mid
    return (low + high) * 0.5


def downsize(maps, size):
    """Box-filter maps to `size`; cutout alpha keeps the coverage of the full-size atlas."""
    out = {}
    for name, array in maps.items():
        factor = array.shape[0] // size
        if factor <= 1:
            out[name] = array
            continue
        small = array.reshape(size, factor, size, factor, -1).mean(axis=(1, 3))
        if name == "normal":
            vec = small[..., :3] * 2.0 - 1.0
            vec /= np.maximum(np.linalg.norm(vec, axis=-1, keepdims=True), 1e-6)
            small = vec * 0.5 + 0.5
        if name == "color" and array.shape[-1] == 4:
            target = (array[..., 3] > CUTOFF).mean()
            small[..., 3] = np.clip(small[..., 3] * _coverage_gain(small[..., 3], target), 0.0, 1.0)
        out[name] = small.astype(np.float32)
    return out


def _png_rows(raw, channels):
    """Choose the cheapest PNG filter per row (types 0-4)."""
    raw = raw.astype(np.int16)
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


def png_bytes(array):
    """Deterministic 8-bit PNG (RGB or RGBA) of a bottom-up float array."""
    channels = 4 if array.shape[-1] == 4 else 3
    data = np.clip(np.rint(array[::-1, :, :channels] * 255.0), 0, 255).astype(np.uint8)
    height, width = data.shape[:2]
    filtered = _png_rows(data.reshape(height, width * channels), channels)

    def chunk(kind, payload):
        body = kind + payload
        return struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 6 if channels == 4 else 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(filtered.tobytes(), 9))
            + chunk(b"IEND", b""))


def to_images(maps, prefix):
    """Embed maps as packed Blender images (colour in sRGB, data maps non-colour)."""
    import bpy

    images = {}
    with TemporaryDirectory() as tmp:
        for name, array in maps.items():
            path = Path(tmp) / f"{prefix}_{name}.png"
            path.write_bytes(png_bytes(array))
            image = bpy.data.images.load(str(path))
            image.colorspace_settings.name = "sRGB" if name == "color" else "Non-Color"
            image.name = f"{prefix}_{name}"
            image.pack()
            images[name] = image
    return images
