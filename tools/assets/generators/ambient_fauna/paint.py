"""Procedural texture atlases for ambient fauna, painted directly in numpy (ART-009).

Regions of the atlas are rectangles. A *planar* region is painted on its own
grid from part-local coordinates (feathers, wing membranes, scaled legs). A
*projected* region (a sculpted body) is rasterized from its UV triangles so
each texel knows its rest-pose position and normal, and is painted from those.
The result is one RGBA base-color image (alpha used only for feather and wing
outlines), a constant-free roughness channel and a dielectric material.
"""

import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np


class Rect:
    def __init__(self, x0, y0, x1, y1):
        self.x0, self.y0, self.x1, self.y1 = x0, y0, x1, y1

    def map(self, uv):
        """Part-local (u, v) in [0, 1] to atlas UV, kept half a texel inside the rect."""
        uv = np.asarray(uv, dtype=np.float64)
        return np.stack((self.x0 + uv[..., 0] * (self.x1 - self.x0), self.y0 + uv[..., 1] * (self.y1 - self.y0)),
                        axis=-1)

    def pixels(self, size):
        return (int(round(self.x0 * size)), int(round(self.y0 * size)),
                int(round(self.x1 * size)), int(round(self.y1 * size)))


def shrink(rect, size, texels=1.5):
    """Inset a rect so bilinear sampling never reads a neighbour region."""
    pad = texels / size
    return Rect(rect.x0 + pad, rect.y0 + pad, rect.x1 - pad, rect.y1 - pad)


# ---------------------------------------------------------------- noise


def _hash(ix, iy, iz, seed):
    value = (ix * 73856093) ^ (iy * 19349663) ^ (iz * 83492791) ^ ((seed & 0xFFFF) * 2654435761)
    value = (value ^ (value >> 13)) * 1274126177
    value = value ^ (value >> 16)
    return (value & 0xFFFFFF) / float(0xFFFFFF)


def value_noise3(points, frequency, seed):
    """Smooth lattice noise in [0, 1] at 3D points (N, 3)."""
    p = np.asarray(points, dtype=np.float64) * frequency
    base = np.floor(p).astype(np.int64)
    f = p - base
    f = f * f * (3.0 - 2.0 * f)
    result = np.zeros(len(p))
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                corner = _hash(base[:, 0] + dx, base[:, 1] + dy, base[:, 2] + dz, seed)
                wx = f[:, 0] if dx else 1.0 - f[:, 0]
                wy = f[:, 1] if dy else 1.0 - f[:, 1]
                wz = f[:, 2] if dz else 1.0 - f[:, 2]
                result += corner * wx * wy * wz
    return result


def fbm3(points, frequency, seed, octaves=3):
    total, weight, norm = np.zeros(len(points)), 1.0, 0.0
    for octave in range(octaves):
        total += weight * value_noise3(points, frequency * (2.0 ** octave), seed + 17 * octave)
        norm += weight
        weight *= 0.5
    return total / norm


def noise2(u, v, frequency, seed, octaves=3):
    points = np.stack((np.ravel(u), np.ravel(v), np.zeros(np.size(u))), axis=-1)
    return fbm3(points, frequency, seed, octaves).reshape(np.shape(u))


def smoothstep(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def mix(a, b, t):
    a, b = np.asarray(a, dtype=np.float64), np.asarray(b, dtype=np.float64)
    t = np.asarray(t, dtype=np.float64)[..., None]
    return a + (b - a) * t


def srgb(r, g, b):
    """Authoring colors are display sRGB; atlases store sRGB too (the PNG is tagged sRGB)."""
    return np.array((r, g, b), dtype=np.float64)


# ---------------------------------------------------------------- rasterization


def rasterize(uv_pixels, attributes, size, rect_pixels):
    """Interpolate per-corner attributes over UV triangles inside one rect.

    uv_pixels: (M, 3, 2) in texel units; attributes: (M, 3, C). Returns
    (values (H, W, C), covered (H, W)) for the rect's texel block.
    """
    x0, y0, x1, y1 = rect_pixels
    width, height = x1 - x0, y1 - y0
    channels = attributes.shape[2]
    values = np.zeros((height, width, channels))
    covered = np.zeros((height, width), dtype=bool)
    for tri, attr in zip(uv_pixels, attributes):
        low = np.floor(tri.min(axis=0)).astype(int)
        high = np.ceil(tri.max(axis=0)).astype(int)
        lx, ly = max(low[0], x0), max(low[1], y0)
        hx, hy = min(high[0], x1), min(high[1], y1)
        if hx <= lx or hy <= ly:
            continue
        xs, ys = np.meshgrid(np.arange(lx, hx) + 0.5, np.arange(ly, hy) + 0.5)
        (ax, ay), (bx, by), (cx, cy) = tri
        det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(det) < 1e-12:
            continue
        w0 = ((by - cy) * (xs - cx) + (cx - bx) * (ys - cy)) / det
        w1 = ((cy - ay) * (xs - cx) + (ax - cx) * (ys - cy)) / det
        w2 = 1.0 - w0 - w1
        inside = (w0 >= -0.02) & (w1 >= -0.02) & (w2 >= -0.02)
        if not inside.any():
            continue
        block = w0[..., None] * attr[0] + w1[..., None] * attr[1] + w2[..., None] * attr[2]
        rows, cols = ys[inside].astype(int) - y0, xs[inside].astype(int) - x0
        values[rows, cols] = block[inside]
        covered[rows, cols] = True
    return values, covered


def dilate(rgba, covered, steps=8):
    """Bleed painted texels into unpainted neighbours so seams and mips stay clean."""
    rgba = rgba.copy()
    valid = covered.copy()
    for _ in range(steps):
        empty = ~valid
        if not empty.any():
            break
        total = np.zeros_like(rgba)
        count = np.zeros(valid.shape)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            shifted_valid = np.roll(np.roll(valid, dy, axis=0), dx, axis=1)
            mask = shifted_valid & empty
            total += np.where(mask[..., None], np.roll(np.roll(rgba, dy, axis=0), dx, axis=1), 0.0)
            count += mask
        fill = count > 0
        rgba = np.where(fill[..., None], total / np.maximum(count, 1.0)[..., None], rgba)
        valid |= fill
    return rgba


# ---------------------------------------------------------------- atlas


class Atlas:
    """An RGBA canvas whose row index is the v texel (v = 0 at the bottom, as Blender UVs)."""

    def __init__(self, size):
        self.size = size
        self.rgba = np.zeros((size, size, 4))
        self.rough = np.full((size, size), 0.7)

    def grid(self, rect):
        """Part-local (u, v) texel centers for a rect, shaped (H, W)."""
        x0, y0, x1, y1 = rect.pixels(self.size)
        us = (np.arange(x0, x1) + 0.5 - rect.x0 * self.size) / ((rect.x1 - rect.x0) * self.size)
        vs = (np.arange(y0, y1) + 0.5 - rect.y0 * self.size) / ((rect.y1 - rect.y0) * self.size)
        return np.meshgrid(np.clip(us, 0, 1), np.clip(vs, 0, 1))

    def put(self, rect, rgba, rough):
        x0, y0, x1, y1 = rect.pixels(self.size)
        self.rgba[y0:y1, x0:x1] = rgba
        self.rough[y0:y1, x0:x1] = rough

    def paint_planar(self, rect, painter):
        u, v = self.grid(rect)
        rgba, rough = painter(u, v)
        self.put(rect, rgba, rough)

    def paint_projected(self, rect, uv, positions, normals, painter):
        """`uv` (M, 3, 2) atlas UVs of the body triangles; positions/normals (M, 3, 3)."""
        pixels = rect.pixels(self.size)
        attributes = np.concatenate((positions, normals), axis=2)
        values, covered = rasterize(uv * self.size, attributes, self.size, pixels)
        flat = values.reshape(-1, 6)
        normal = flat[:, 3:]
        normal = normal / np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        rgba, rough = painter(flat[:, :3], normal)
        height, width = covered.shape
        rgba = rgba.reshape(height, width, 4)
        rough = np.broadcast_to(np.asarray(rough, dtype=np.float64), (height * width,)).reshape(height, width)
        packed = np.concatenate((rgba, rough[..., None]), axis=2)
        packed = dilate(packed, covered, steps=10)
        self.put(rect, packed[..., :4], packed[..., 4])


def _png(array, channels):
    """8-bit PNG from a float array (rows bottom-up as Blender stores pixels)."""
    data = np.clip(np.rint(array[::-1, :, :channels] * 255.0), 0, 255).astype(np.uint8)
    height, width = data.shape[:2]
    rows = np.concatenate((np.zeros((height, 1), dtype=np.uint8), data.reshape(height, width * channels)), axis=1)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    color_type = 6 if channels == 4 else 2
    header = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows.tobytes(), 9))
            + chunk(b"IEND", b""))


def _load(name, png, color_space):
    with TemporaryDirectory() as directory:
        path = Path(directory) / f"{name}.png"
        path.write_bytes(png)
        image = bpy.data.images.load(str(path))
        image.colorspace_settings.name = color_space
        image.name = name
        image.pack()
    return image


def material(atlas, name, alpha_cutoff=None):
    """One single-sided dielectric glTF material: sRGB base color (+ alpha mask) and roughness."""
    # Atlas rows run bottom-up (row index = v texel), as Blender stores pixels; _png flips once.
    color = _load(f"{name} color", _png(atlas.rgba, 4 if alpha_cutoff else 3), "sRGB")
    orm = np.zeros((atlas.size, atlas.size, 3))
    orm[..., 0] = 1.0
    orm[..., 1] = atlas.rough
    rough_image = _load(f"{name} orm", _png(orm, 3), "Non-Color")
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Metallic"].default_value = 0.0
    shader.inputs["Specular IOR Level"].default_value = 0.5
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = color
    links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    roughness = nodes.new("ShaderNodeTexImage")
    roughness.image = rough_image
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(roughness.outputs["Color"], split.inputs["Color"])
    links.new(split.outputs["Green"], shader.inputs["Roughness"])
    if alpha_cutoff:
        if hasattr(mat, "blend_method"):
            mat.blend_method = "CLIP"
        if hasattr(mat, "alpha_threshold"):
            mat.alpha_threshold = alpha_cutoff
        test = nodes.new("ShaderNodeMath")
        test.operation = "GREATER_THAN"
        test.inputs[1].default_value = alpha_cutoff
        links.new(texture.outputs["Alpha"], test.inputs[0])
        links.new(test.outputs["Value"], shader.inputs["Alpha"])
    return mat


def save_preview(atlas, path):
    """Debug helper: write the atlas as a PNG for inspection."""
    Path(path).write_bytes(_png(atlas.rgba, 4))
