"""The near-white module texture and its alpha-clipped material (ART-016: the material colour sets the hue).

Left half: strand cards, pale strand clumps with gaps, thinning to ragged tips toward v = 0. Right half: opaque
hair for shells, braids and tubes, with fine strand streaks; its lowest rows (`FRINGE_V`) end in strand tips of
uneven length, so a shell's hairline and a beard's border break up into hair instead of a polygon edge. Values
stay near white so the client's hair colour multiplies to the chosen hue; a little variation keeps the strands
readable.
"""

from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

from generators.forest_kit.botanical_atlas import png_rgba_bytes

SIZE = 256
ALPHA_CUTOFF = 0.45
# UV rows of the tie band in the solid half (v grows upward in Blender UVs).
TIE_V = (0.93, 0.99)
# Rows of the solid half whose alpha ends in strand tips; solid parts that must stay whole start above it.
FRINGE_V = 0.045
SOLID_FROM_V = 0.05


def _cards(rng, u, v):
    """Strand clumps with gaps between them: roots at v = 1, ragged tapering tips toward v = 0."""
    card = np.zeros(u.shape + (4,))
    card[..., :3] = 0.80
    alpha = np.zeros_like(u)
    for _ in range(26):
        root = rng.uniform(0.0, 1.0)
        drift = rng.uniform(-0.06, 0.06)
        centre = root + drift * (1 - v) + rng.uniform(-0.02, 0.02) * np.sin(np.pi * v * rng.uniform(1, 3))
        tip = rng.uniform(0.0, 0.42)
        width = rng.uniform(0.010, 0.024) * (0.35 + 0.65 * np.clip((v - tip) / (1 - tip), 0, 1))
        stroke = np.exp(-(((u - centre) / width) ** 2)) * np.clip((v - tip) * 20, 0, 1)
        # Wrap across the seam so tiled cards stay continuous.
        stroke += np.exp(-(((u - centre + np.sign(centre - 0.5)) / width) ** 2)) * np.clip((v - tip) * 20, 0, 1)
        shade = rng.uniform(0.74, 1.0)
        card[..., :3] = card[..., :3] * (1 - stroke[..., None]) + shade * stroke[..., None]
        alpha = np.maximum(alpha, stroke)
    card[..., 3] = np.clip(alpha * 1.15, 0, 1)
    return card


def _fringe(rng, columns, v):
    """Alpha of the solid half: whole above `FRINGE_V`; below it, locks three to six texels wide, each ending in
    a rounded point at its own height with a notch between neighbours (the columns wrap, as shells repeat the
    texture round the head). Smooth per texel, so the filtered edge curves instead of stepping."""
    tips = np.full(columns, FRINGE_V)
    start = 0
    while start < columns:
        width = int(rng.integers(3, 7))
        span = np.arange(start, min(columns, start + width)) + 0.5
        centre = start + width / 2
        reach = FRINGE_V * rng.uniform(0.0, 0.75)
        tips[start:start + width] = reach + (FRINGE_V - reach) * ((span - centre) / (width / 2)) ** 2
        start += width
    return np.clip((v - tips[None, :]) / 0.006, 0, 1)


def pixels(seed):
    """Bottom-up float RGBA texture."""
    rng = np.random.default_rng(seed)
    half = SIZE // 2
    u, v = np.meshgrid((np.arange(half) + 0.5) / half, (np.arange(SIZE) + 0.5) / SIZE)
    card = _cards(rng, u, v)
    streak = np.zeros((SIZE, half))
    for _ in range(180):
        x = rng.uniform(0, 1)
        width = rng.uniform(0.003, 0.010)
        streak += np.exp(-(((u - x) / width) ** 2)) * rng.uniform(-1, 1)
    solid = np.ones((SIZE, half, 4))
    # Stronger strand streaks: opaque hair read as one flat colour (a painted shell, a pasted beard).
    solid[..., :3] = np.clip(0.84 + 0.10 * streak, 0.62, 1.0)[..., None]
    solid[..., 3] = _fringe(rng, half, v)
    # The top band is a darker tie (leather wrap, cord): still the hair hue, read as a separate wrap.
    tie = v > TIE_V[0] - 0.01
    solid[tie, :3] = (0.30 + 0.04 * streak[tie])[..., None]
    return np.concatenate((card, solid), axis=1)


def material(seed):
    with TemporaryDirectory() as directory:
        path = Path(directory) / "identity_hair.png"
        path.write_bytes(png_rgba_bytes(np.clip(pixels(seed), 0, 1)))
        image = bpy.data.images.load(str(path))
        image.pack()
    image.name = "identity_hair"
    mat = bpy.data.materials.new("Identity hair")
    mat.use_nodes = True
    mat.use_backface_culling = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.72
    texture = mat.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = image
    links = mat.node_tree.links
    links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    threshold = mat.node_tree.nodes.new("ShaderNodeMath")
    threshold.operation = "GREATER_THAN"
    threshold.inputs[1].default_value = ALPHA_CUTOFF
    links.new(texture.outputs["Alpha"], threshold.inputs[0])
    links.new(threshold.outputs[0], shader.inputs["Alpha"])
    return mat
