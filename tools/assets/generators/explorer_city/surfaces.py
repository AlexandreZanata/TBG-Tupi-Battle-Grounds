"""One original, shared frontier PBR trimsheet for masonry, timbers and dyed crafts."""

from math import tau

import bpy
import numpy as np

from generators.outpost_kit import textures
from generators.outpost_kit.builder import REGIONS
from generators.sculpt import bake

# Four columns of two custom rows occupy the bottom half of the shared sheet.
# Named sample regions within each strip give every craft a consistent dye lot.
SWATCHES = (
    ("indigo", (42, 75, 103), "cloth"),
    ("teal", (55, 118, 108), "cloth"),
    ("madder", (158, 66, 47), "cloth"),
    ("ochre", (204, 149, 68), "cloth"),
    ("linen", (208, 190, 142), "cloth"),
    ("bone", (203, 178, 134), "calcite"),
    ("bronze", (154, 114, 67), "alloy"),
    ("patina", (63, 123, 116), "alloy"),
    ("leaf", (76, 130, 73), "leaf"),
    ("leaflight", (128, 153, 66), "leaf"),
    ("pot", (173, 96, 65), "ceramic"),
    ("bluepot", (49, 112, 132), "ceramic"),
    ("slate", (65, 77, 75), "calcite"),
    ("amber", (249, 161, 68), "glow"),
    ("quartz", (103, 207, 193), "glow"),
    ("pitch", (49, 45, 39), "charcoal"),
)
SWATCH_INDEX = {record[0]: i for i, record in enumerate(SWATCHES)}


def uv(region, s, t):
    if region in REGIONS:
        x, y, xx, yy = REGIONS[region]
        y, yy = 0.5 + 0.5 * y, 0.5 + 0.5 * yy
    else:
        i = SWATCH_INDEX[region]
        x, y = (i % 8) / 8, (i // 8) / 4
        xx, yy = x + 1 / 8, y + 1 / 4
    margin = 0.005
    return (x + margin + (xx - x - 2 * margin) * s, y + margin + (yy - y - 2 * margin) * t)


def _swatch(kind, rgb, u, v, rng):
    coarse = np.sin(tau * (u * 2.1 + v * 0.57)) * np.cos(tau * (v * 1.4 - u * 0.35))
    noise = rng.normal(0, 0.45, u.shape)
    height = 0.36 * coarse + 0.07 * noise
    rough, metal = 0.78, 0.0
    color = np.ones((*u.shape, 3)) * np.array(rgb) / 255.0
    if kind == "cloth":
        h = 0.075 * np.cos(tau * u * 34) + 0.085 * np.cos(tau * v * 39 + np.sin(tau * u * 15) * 0.4)
        height = 0.18 * coarse + h + 0.04 * noise
        # One broad loom border with a step-diamond motif; no fine, high-contrast repeats.
        border = (v < 0.20) | (v > 0.86)
        lozenge = abs((u * 4) % 1 - 0.5) * 1.7 + abs(v - 0.11) * 5 < 0.40
        selvage = ((v > 0.165) & (v < 0.19)) | ((v > 0.85) & (v < 0.875))
        color *= np.where(border, 0.76, 1.0)[..., None]
        color = np.where(
            (lozenge | selvage)[..., None], 0.42 * color + 0.58 * np.array([0.81, 0.68, 0.43]), color
        )
        rough = 0.86
    elif kind == "leaf":
        rib = (
            np.exp(-abs(u - 0.5) * 63)
            + 0.54 * np.maximum(0, np.cos((v + abs(u - 0.5) * 0.52) * tau * 5)) ** 11
        )
        height = 0.5 * rib + 0.2 * coarse
        color *= (0.78 + 0.21 * np.sin(np.pi * u) + 0.20 * rib)[..., None]
    elif kind == "alloy":
        patina = np.clip((coarse - 0.3) * 1.4, 0, 1)
        color = (
            color * (1 - 0.35 * patina[..., None]) + np.array([0.12, 0.30, 0.26]) * 0.45 * patina[..., None]
        )
        rough, metal = 0.48, 0.73
    elif kind == "ceramic":
        lines = ((v > 0.73) & (v < 0.77)) | ((v > 0.79) & (v < 0.81))
        color = np.where(lines[..., None], color * 0.62 + 0.30, color)
        rough = 0.40
    elif kind == "calcite":
        vein = np.exp(-abs(np.sin(tau * (u * 1.7 + v * 0.6 + coarse * 0.20))) * 17)
        color *= (0.91 + 0.06 * coarse + 0.09 * vein)[..., None]
        rough = 0.71
    elif kind == "glow":
        height *= 0.24
        color *= (0.80 + 0.17 * v + 0.07 * coarse)[..., None]
        rough = 0.34
    color *= (1 + 0.075 * height)[..., None]
    gy, gx = np.gradient(height)
    n = np.stack((-gx, -gy, np.ones_like(gx)), axis=-1)
    n = n / np.linalg.norm(n, axis=-1, keepdims=True) * 0.5 + 0.5
    orm = np.stack(
        (
            np.clip(0.94 + 0.08 * height, 0.7, 1),
            np.clip(rough + 0.04 * height, 0, 1),
            np.full_like(u, metal),
        ),
        axis=-1,
    )
    # Images passed to Blender are linear; palette entries above are display colors.
    return np.where(color <= 0.04045, color / 12.92, ((color + 0.055) / 1.055) ** 2.4), n, orm


def material(params, size):
    name = f"Explorer City | shared artisan trims {size}"
    if existing := bpy.data.materials.get(name):
        return existing
    oldcolor, oldnormal, oldorm = textures.paint(params, 6124, size=size, weathered=True)
    maps = {}
    outputs = []
    for role, old in zip(("color", "normal", "orm"), (oldcolor, oldnormal, oldorm)):
        edge = old.shape[0]
        output = np.ones_like(old)
        output[edge // 2 :] = 0.5 * (old[::2] + old[1::2])
        outputs.append(output)
    emission = np.ones_like(oldorm)
    emission[..., :3] = 0
    for i, (_, rgb, kind) in enumerate(SWATCHES):
        edge = size
        h, w = edge // 4, edge // 8
        v, u = np.mgrid[0:h, 0:w]
        patches = _swatch(kind, rgb, (u + 0.5) / w, (v + 0.5) / h, np.random.default_rng(1745 + i))
        for output, patch in zip(outputs, patches):
            m = output.shape[0]
            if m != size:
                patch = 0.25 * (patch[::2, ::2] + patch[1::2, ::2] + patch[::2, 1::2] + patch[1::2, 1::2])
            a, b = (i // 8) * m // 4, (i % 8) * m // 8
            output[a : a + m // 4, b : b + m // 8, :3] = patch
        if kind == "glow":
            half = size // 2
            a, b = (i // 8) * half // 4, (i % 8) * half // 8
            emission[a : a + half // 4, b : b + half // 8, :3] = np.array(
                [0.31, 0.096, 0.018] if i == 13 else [0.042, 0.19, 0.16]
            )
    for role, array in zip(("color", "normal", "orm", "glow"), (*outputs, emission)):
        maps[role] = bake.new_image(
            "city_" + role, array.shape[0], "sRGB" if role in ("color", "glow") else "Non-Color"
        )
        bake.store(maps[role], array)
    mat = bake.runtime_material(maps)
    mat.name = name
    tree = mat.node_tree
    emitter = tree.nodes.new("ShaderNodeTexImage")
    emitter.image = maps["glow"]
    shader = tree.nodes["Principled BSDF"]
    shader.inputs["Emission Strength"].default_value = 0.75
    tree.links.new(emitter.outputs["Color"], shader.inputs["Emission Color"])
    bake.pack(maps)
    return mat
