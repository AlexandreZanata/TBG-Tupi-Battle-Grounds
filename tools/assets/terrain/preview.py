"""Review images for the terrain library (host side, needs Pillow).

`tile_sheet` shows each layer tiled 3x3, flat and lit, to expose seams and
repetition. `composite` mixes the four layers over a 24 m test patch with the
same height blending the client uses, for the Blender game-camera render.
"""

from pathlib import Path

import numpy as np
from PIL import Image

from . import maps
from .build import BLEND, LAYERS, OUTPUT, WORK, recipe

SUN = np.array([0.45, 0.62, 0.64])
SUN /= np.linalg.norm(SUN)


def load(proposal):
    directory = OUTPUT / proposal.upper()
    arrays = {name: np.asarray(Image.open(directory / f"{name}.png")) for name in ("albedo_height", "normal", "orm")}
    size = arrays["normal"].shape[1]
    return {name: [array[index * size:(index + 1) * size] for index in range(len(LAYERS))]
            for name, array in arrays.items()}


def shade(albedo_srgb, normal_rgb, orm):
    """Lambert sun plus occluded sky, for a quick lit look."""
    albedo = maps.srgb_to_linear(albedo_srgb[..., :3] / 255.0)
    normal = normal_rgb / 255.0 * 2.0 - 1.0
    # Texture +Y is image-up; on a ground plane seen from the south it maps to world +Z (away).
    lit = np.clip(normal @ np.array([SUN[0], SUN[2], SUN[1]]), 0.0, None)
    occlusion = orm[..., 0] / 255.0
    light = 2.2 * lit + 0.55 * occlusion
    return maps.linear_to_srgb(albedo * light[..., None])


def tile_sheet(proposal, cell_px=480):
    layers = load(proposal)
    rows = []
    for index in range(len(LAYERS)):
        albedo = layers["albedo_height"][index]
        tiled = np.tile(albedo[..., :3], (3, 3, 1))
        lit = shade(np.tile(albedo, (3, 3, 1)), np.tile(layers["normal"][index], (3, 3, 1)),
                    np.tile(layers["orm"][index], (3, 3, 1)))
        height = np.tile(albedo[..., 3:4], (3, 3, 3))
        images = [Image.fromarray(tiled), Image.fromarray(maps.to_bytes(lit)), Image.fromarray(height)]
        rows.append([image.resize((cell_px, cell_px), Image.LANCZOS) for image in images])
    sheet = Image.new("RGB", (cell_px * 3, cell_px * len(rows)))
    for row, images in enumerate(rows):
        for column, image in enumerate(images):
            sheet.paste(image, (column * cell_px, row * cell_px))
    out = WORK / f"{proposal}-tiles.png"
    sheet.save(out)
    return out


def _value_noise(shape, cell, seed):
    random = np.random.default_rng(seed)
    grid = random.random((shape[0] // cell + 2, shape[1] // cell + 2))
    image = Image.fromarray((grid * 255).astype(np.uint8)).resize(
        (grid.shape[1] * cell, grid.shape[0] * cell), Image.BICUBIC)
    return np.asarray(image, dtype=np.float64)[: shape[0], : shape[1]] / 255.0


def test_weights(extent_m, grid_n):
    """Layer weights on a 1 m vertex grid, like the client's ground chunks:
    a curving path, a pond bank in one corner, soil patches under trees."""
    axis = (np.arange(grid_n) + 0.5) / grid_n * extent_m - extent_m / 2
    x, z = np.meshgrid(axis, axis)
    rough = (_value_noise((grid_n, grid_n), 3, 11) - 0.5) * 0.9
    path_center = 1.8 * np.sin(z * 0.22) - 1.0
    path = np.clip((1.6 - np.abs(x - path_center) + rough) / 0.8, 0.0, 1.0)
    pond = np.hypot(np.maximum(x - 6.0, 0.0), np.maximum(-z - 6.0, 0.0))
    wet = np.clip((3.0 - pond + rough) / 1.5, 0.0, 1.0) * (x > 3.0) * (z < -3.0)
    soil = np.clip((_value_noise((grid_n, grid_n), 6, 12) - 0.58) / 0.15, 0.0, 1.0)
    soil = np.maximum(soil, np.clip((4.0 - np.hypot(x + 7.0, z + 6.0)) / 2.0, 0.0, 1.0))
    weights = np.zeros((grid_n, grid_n, 4))
    weights[..., 3] = wet
    weights[..., 2] = path * (1 - wet)
    weights[..., 1] = soil * (1 - weights[..., 2]) * (1 - wet)
    weights[..., 0] = np.clip(1 - weights[..., 1:].sum(axis=-1), 0.0, 1.0)
    water = (x > 7.5) & (z < -7.5)
    return weights, water


def composite(proposal, extent_m=24.0, px=2048):
    """Albedo, normal and ORM of a height-blended 24 m patch, as PNG files."""
    _, document = recipe(proposal)
    layers = load(proposal)
    weights_grid, water_grid = test_weights(extent_m, int(extent_m) + 1)
    weights = np.stack([np.asarray(Image.fromarray(weights_grid[..., i].astype(np.float32), mode="F")
                                   .resize((px, px), Image.BILINEAR)) for i in range(4)], axis=-1)
    coordinates = (np.arange(px) + 0.5) / px * extent_m
    blended = {"albedo": 0.0, "normal": 0.0, "orm": 0.0}
    samples = []
    for index, layer in enumerate(LAYERS):
        tiling = document["layers"][layer]["tiling_m"]
        size = layers["normal"][index].shape[0]
        idx = (np.floor(coordinates / tiling * size).astype(int)) % size
        rows, cols = np.meshgrid(idx, idx, indexing="ij")
        samples.append({name: layers[name][index][rows, cols].astype(np.float64) / 255.0
                        for name in ("albedo_height", "normal", "orm")})
    score = np.stack([samples[i]["albedo_height"][..., 3] * BLEND["height_scale"] + weights[..., i]
                      for i in range(4)], axis=-1)
    score = np.where(weights > 0.001, score, -1.0)
    blend = np.clip(score - (score.max(axis=-1, keepdims=True) - BLEND["depth"]), 0.0, None)
    blend /= np.maximum(blend.sum(axis=-1, keepdims=True), 1e-6)
    for index in range(4):
        w = blend[..., index:index + 1]
        blended["albedo"] = blended["albedo"] + w * maps.srgb_to_linear(samples[index]["albedo_height"][..., :3])
        blended["normal"] = blended["normal"] + w * (samples[index]["normal"] * 2.0 - 1.0)
        blended["orm"] = blended["orm"] + w * samples[index]["orm"]
    normal = blended["normal"] / np.linalg.norm(blended["normal"], axis=-1, keepdims=True)
    out = {}
    for name, array in (("albedo", maps.linear_to_srgb(blended["albedo"])), ("normal", normal * 0.5 + 0.5),
                        ("orm", blended["orm"])):
        path = WORK / f"{proposal}-composite-{name}.png"
        Image.fromarray(maps.to_bytes(array)).save(path)
        out[name] = path
    return out


def render(proposal, out_name=None, blender_run=None):
    """Game-camera render of the composite patch with the raptor for scale."""
    paths = composite(proposal)
    out = WORK / (out_name or f"{proposal}-game-view.png")
    if blender_run is None:
        from factory import blender
        blender_run = blender.run
    raptor = OUTPUT.parent / "creatures" / "raptor_forest" / "lod0.glb"
    script = Path(__file__).with_name("preview_render.py")
    blender_run(script, [paths["albedo"], paths["normal"], paths["orm"], raptor, out],
                WORK / f"render-{proposal}.log", 900)
    return out
