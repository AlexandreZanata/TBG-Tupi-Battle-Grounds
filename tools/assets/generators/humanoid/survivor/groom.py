"""Tapered, pigment-varied filaments on a compact alpha-tested strip for the outer hair layers."""

from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

from generators.forest_kit.botanical_atlas import png_rgba_bytes


def material(appearance, seed):
    rng = np.random.default_rng(seed)
    size = 256
    u, v = np.meshgrid((np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size)
    base = np.array([appearance["hair_" + c] for c in "rgb"])
    color = np.zeros((size, size, 4))
    color[:, :, :3] = base * 1.45
    alpha = np.zeros_like(u)
    for i in range(126):
        root = rng.uniform(-0.05, 1.05)
        length = rng.uniform(0.65, 1.0)
        # Each lock thins into individual tips as it departs the scalp.
        end = 0.50 + (root - 0.50) * rng.uniform(0.25, 0.95) + rng.uniform(-0.12, 0.12)
        center = (
            root * v + end * (1 - v) + rng.uniform(-0.039, 0.039) * np.sin(np.pi * v)
        )
        width = rng.uniform(0.0024, 0.0080) * (0.35 + 0.65 * np.sqrt(v))
        stroke = np.exp(-(((u - center) / width) ** 2)) * np.clip(
            (v + length - 1) * 19, 0, 1
        )
        pigment = (
            base * (0.65 + rng.random() * 1.65)
            + np.array((0.085, 0.060, 0.039)) * rng.random() ** 2
        )
        color[:, :, :3] = (
            color[:, :, :3] * (1 - stroke[..., None]) + pigment * stroke[..., None]
        )
        alpha += (1 - alpha) * stroke
    color[:, :, 3] = alpha
    with TemporaryDirectory() as directory:
        path = Path(directory) / "survivor_filaments.png"
        path.write_bytes(png_rgba_bytes(np.clip(color, 0, 1)))
        image = bpy.data.images.load(str(path))
        image.pack()
    mat = bpy.data.materials.new("Swept hair filaments")
    mat.use_nodes = True
    mat.use_backface_culling = True
    mat.blend_method = "CLIP"
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.75
    tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
    tex.image = image
    links = mat.node_tree.links
    links.new(tex.outputs["Color"], shader.inputs["Base Color"])
    threshold = mat.node_tree.nodes.new("ShaderNodeMath")
    threshold.operation = "GREATER_THAN"
    threshold.inputs[1].default_value = 0.43
    links.new(tex.outputs["Alpha"], threshold.inputs[0])
    links.new(threshold.outputs[0], shader.inputs["Alpha"])
    return mat
