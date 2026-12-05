"""The near-white module textures and their alpha-clipped materials (ART-016: the material colour sets the hue).

`identity_hair`, an atlas of two regions, each spanning the full width and wrapping across it so shells and
cards repeat it without a seam:

- strand cards (bottom): clumps of fine hairs, roots at the top of the region, thinning to tips of uneven
  length below;
- opaque hair (top): fine strands over clump shading for shells, braids and tubes; its lowest rows
  (`FRINGE_V`) end in single hair tips, so a hairline breaks up into hair instead of a polygon edge; its top
  rows (`TIE_V`) a darker tie band.

`identity_fur`, a tile wrapping both ways for the fur layers of beards and scalps: short hairs combed down
(-v), mostly in clumps, each strongest on its axis and as strong as its length class, so a layer whose
vertex alpha is lower keeps only the longer hairs, and thinner. Values stay near white so the client's hair colour multiplies to the chosen
hue; the variation between hairs keeps them readable.
"""

from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

from generators.forest_kit.botanical_atlas import png_rgba_bytes

from .strands import RAMP, path, stroke

SIZE = 1024
FUR_SIZE = 512
ALPHA_CUTOFF = 0.45
CARD = "card"
SOLID = "solid"
# Atlas rows of each region (v grows upward in Blender UVs); a clear gutter keeps the solid region's tips
# from filtering into the cards' roots.
CARD_V = (0.0, 0.48)
SOLID_V = (0.5, 1.0)
# Region-local rows of the solid region: the tie band at its top, the strand tips at its bottom; solid parts
# that must stay whole start above the tips.
TIE_V = (0.93, 0.99)
FRINGE_V = 0.06
SOLID_FROM_V = 0.065
# Metres of face one repeat of the fur tile covers, and the clumps (5 to 11 hairs each) and loose hairs drawn
# on it.
FUR_TILE_M = 0.05
FUR_CLUMPS = 260
FUR_LOOSE = 600


def atlas(region, u, v):
    """Atlas coordinates of region-local (u, v), both in 0..1 (u may run on: the regions wrap across)."""
    low, high = SOLID_V if region == SOLID else CARD_V
    return (float(u), low + (high - low) * float(v))


def _cards(rng, rows, cols):
    """Strand clumps: roots at the top row, converging toward each clump's tip at its own height."""
    alpha = np.zeros((rows, cols))
    value = np.full((rows, cols), 0.82)
    for _ in range(36):
        centre = rng.uniform(0, cols)
        tip = rng.uniform(0.0, 0.42) * rows
        spread = rng.uniform(7.0, 15.0)
        lean = rng.uniform(-0.10, 0.10)
        for _ in range(int(rng.integers(16, 28))):
            offset = rng.normal(0.0, spread)
            low = float(np.clip(tip + rng.normal(0.0, 0.05 * rows), 0.0, 0.9 * rows))
            wave = rng.uniform(0.0, 2.5)
            phase = rng.uniform(0, np.pi * 2)
            points = []
            for k in range(9):
                s = k / 8
                y = rows - 0.5 + (low - rows + 0.5) * s
                x = centre + offset * (1 - 0.6 * s) + lean * (rows - y) + wave * np.sin(phase + 5 * s)
                points.append((x, y))
            base = rng.uniform(0.70, 1.0)
            widths = np.linspace(rng.uniform(1.8, 2.8), 0.7, 9)
            shades = np.linspace(base * 0.80, min(1.0, base * 1.06), 9)
            stroke(alpha, value, points, widths, 1.0, shades, wrap_y=False)
    # The roots end in a closed mass, so a card's base reads as hair leaving the head, not a cut edge.
    v = (np.arange(rows) + 0.5) / rows
    root = np.clip((v - 0.86) / 0.10, 0, 1)[:, None]
    value = value * (1 - 0.6 * root) + 0.74 * 0.6 * root
    return value, np.clip(np.maximum(alpha * 1.2, root * 0.95), 0, 1)


def _solid(rng, rows, cols):
    """Opaque hair: clumps (periodic across, so it wraps), fine strands of uneven length over them, single
    hair tips in the fringe rows and the tie band at the top."""
    u = (np.arange(cols) + 0.5) / cols
    v = (np.arange(rows) + 0.5) / rows
    clump = np.zeros(cols)
    for frequency, weight in ((6, 0.5), (11, 0.35), (23, 0.25)):
        clump += weight * np.cos(np.pi * 2 * (frequency * u + rng.uniform(0, 1)))
    value = np.tile(0.80 + 0.07 * clump / 1.1, (rows, 1))
    strands = np.zeros((rows, cols))
    shade = np.full((rows, cols), 0.80)
    for _ in range(1100):
        x = rng.uniform(0, cols)
        start, end = sorted(rng.uniform(0, rows, 2))
        if end - start < 0.3 * rows:
            end = min(rows, start + 0.3 * rows + rng.uniform(0, 0.3 * rows))
        wave, phase = rng.uniform(0.0, 3.0), rng.uniform(0, np.pi * 2)
        points = [(x + wave * np.sin(phase + 6 * s), start + (end - start) * s) for s in np.linspace(0, 1, 9)]
        tone = rng.uniform(0.60, 1.0)
        stroke(strands, shade, points, np.full(9, rng.uniform(1.0, 2.2)), 1.0, np.full(9, tone), wrap_y=False)
    value = value * (1 - 0.8 * strands) + shade * 0.8 * strands
    alpha = np.ones((rows, cols))
    fringe = v < FRINGE_V
    alpha[fringe] = _fringe(rng, int(fringe.sum()), cols)
    tie = v > TIE_V[0] - 0.01
    value[tie] = 0.30 + 0.06 * (value[tie] - 0.8)
    return value, alpha


def _fringe(rng, rows, cols):
    """Alpha of the solid region's lowest rows: single hairs, grouped in locks, ending at their own height,
    most of them near the top so the edge is dense with a few long hairs reaching down."""
    alpha = np.zeros((rows, cols))
    alpha[-2:] = 1.0
    shade = np.zeros((rows, cols))
    for _ in range(90):
        centre = rng.uniform(0, cols)
        reach = rng.uniform(0.15, 1.0)
        for _ in range(int(rng.integers(5, 10))):
            x = centre + rng.normal(0.0, 4.0)
            low = rows * (1 - reach * rng.uniform(0.3, 1.0) ** 0.5)
            points = [(x + rng.normal(0, 0.6) * s, rows + 1 - (rows + 1 - low) * s) for s in np.linspace(0, 1, 5)]
            stroke(alpha, shade, points, np.linspace(2.6, 0.8, 5), 1.0, np.ones(5), wrap_y=False)
    # Between the locks, a dense short growth so the hairline never shows a gap at the shell's edge.
    for _ in range(500):
        x = rng.uniform(0, cols)
        low = rows * rng.uniform(0.55, 0.95)
        stroke(alpha, shade, [(x, rows + 1), (x + rng.normal(0, 0.8), low)], (2.2, 0.8), 1.0, (1, 1), wrap_y=False)
    return np.clip(alpha * 1.15, 0, 1)


def pixels(seed):
    """Bottom-up float RGBA atlas."""
    rng = np.random.default_rng(seed)
    image = np.zeros((SIZE, SIZE, 4))
    image[..., :3] = 0.82
    card_rows = int(round(CARD_V[1] * SIZE))
    card_value, card_alpha = _cards(rng, card_rows, SIZE)
    image[:card_rows, :, :3] = card_value[..., None]
    image[:card_rows, :, 3] = card_alpha
    low = int(round(SOLID_V[0] * SIZE))
    solid_value, solid_alpha = _solid(rng, SIZE - low, SIZE)
    image[low:, :, :3] = solid_value[..., None]
    image[low:, :, 3] = solid_alpha
    return image


def fur_pixels(seed):
    """Bottom-up float RGBA fur tile: hairs combed toward -v, wrapping both ways. Most hairs grow in clumps
    sharing a heading, a curve, a tone and a length class, so the fur reads as locks with light and dark
    streaks at a distance instead of even noise; loose hairs fill between them."""
    rng = np.random.default_rng(seed + 1)
    alpha = np.zeros((FUR_SIZE, FUR_SIZE))
    value = np.full((FUR_SIZE, FUR_SIZE), 0.80)

    def hair(root, heading, length, bend, tone, peak):
        points = path(root, heading, length, bend, 5)
        width = rng.uniform(4.5, 6.5)
        stroke(alpha, value, points, np.linspace(width, width * 0.35, 6), min(1.0, peak),
               np.linspace(tone * 0.80, min(1.0, tone * 1.06), 6), RAMP)

    for _ in range(FUR_CLUMPS):
        root = np.array((rng.uniform(0, FUR_SIZE), rng.uniform(0, FUR_SIZE)))
        heading, bend = -np.pi / 2 + rng.normal(0.0, 0.16), rng.normal(0.0, 0.30)
        length, tone, peak = rng.uniform(34, 96), rng.uniform(0.62, 1.0), rng.uniform(0.6, 1.0)
        spread = rng.uniform(3.0, 8.0)
        for _ in range(int(rng.integers(5, 12))):
            offset = np.array((rng.normal(0.0, spread), rng.normal(0.0, spread * 0.6)))
            hair(root + offset, heading + rng.normal(0.0, 0.05), length * rng.uniform(0.7, 1.1),
                 bend + rng.normal(0.0, 0.08), tone * rng.uniform(0.92, 1.06), peak * rng.uniform(0.85, 1.05))
    for _ in range(FUR_LOOSE):
        root = (rng.uniform(0, FUR_SIZE), rng.uniform(0, FUR_SIZE))
        hair(root, -np.pi / 2 + rng.normal(0.0, 0.20), rng.uniform(30, 90), rng.normal(0.0, 0.35),
             rng.uniform(0.62, 0.95), rng.uniform(0.6, 1.0))
    image = np.zeros((FUR_SIZE, FUR_SIZE, 4))
    image[..., :3] = value[..., None]
    image[..., 3] = alpha
    return image


def _material(name, image_name, rgba):
    with TemporaryDirectory() as directory:
        file = Path(directory) / f"{image_name}.png"
        file.write_bytes(png_rgba_bytes(np.clip(rgba, 0, 1)))
        image = bpy.data.images.load(str(file))
        image.pack()
    image.name = image_name
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.62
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


def material(seed):
    return _material("Identity hair", "identity_hair", pixels(seed))


def fur_material(seed):
    return _material("Identity fur", "identity_fur", fur_pixels(seed))
