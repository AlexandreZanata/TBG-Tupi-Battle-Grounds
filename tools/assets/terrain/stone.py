"""Generate seamless shared bedrock and roost gravel with measured metre-scale relief."""

import json
from pathlib import Path

import numpy as np

from . import maps


def cloud(rng, size, cells):
    """Smooth, periodic bilinear value noise without an image-processing dependency."""
    table = rng.random((cells, cells))
    axis = np.arange(size) * cells / size
    lo = axis.astype(int)
    hi = (lo + 1) % cells
    factor = axis - lo
    f = factor * factor * (3.0 - 2.0 * factor)
    along = table[:, lo] * (1.0 - f) + table[:, hi] * f
    return along[lo, :] * (1.0 - f[:, None]) + along[hi, :] * f[:, None]


def pebbles(rng, size, cells):
    y, x = np.mgrid[:size, :size] * cells / size
    centers = rng.uniform(0.13, 0.87, (cells, cells, 2))
    fx, fy = x % 1, y % 1
    ix, iy = x.astype(int), y.astype(int)
    shape = np.zeros_like(x)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            u, v = centers[(iy + dy) % cells, (ix + dx) % cells].transpose(2, 0, 1)
            d = ((fx - u - dx) / (0.23 + v * 0.27))**2 + ((fy - v - dy) / (0.21 + u * 0.18))**2
            shape = np.maximum(shape, np.sqrt(np.maximum(0.0, 1.0 - d)))
    return shape


def layer(rng, size, stone):
    u, v = np.meshgrid(np.arange(size) / size, np.arange(size) / size)
    macro = cloud(rng, size, 4)
    fine = cloud(rng, size, 80) * 0.64 + cloud(rng, size, 154) * 0.36
    if stone:
        warp = cloud(rng, size, 11)
        phase = 2 * np.pi * (u * 2 + v * 3) + macro * 11 + warp * 3.1
        # Short, discontinuous mineral seams embedded in chipped rock.
        exposure = np.clip((cloud(rng, size, 9) - 0.49) * 3.7, 0, 1)
        vein = (0.5 + np.cos(phase) * 0.5)**9 * exposure
        grain = pebbles(rng, size, 15)
        height = 0.43 * macro + 0.19 * warp + 0.10 * vein + 0.17 * fine + 0.11 * grain
        color = np.array([0.54, 0.46, 0.365]) * (0.69 + 0.22 * macro + 0.08 * vein
                                                  + 0.15 * fine + 0.07 * grain)[..., None]
        rough = 0.85 - vein * 0.08
    else:
        chips = pebbles(rng, size, 23)
        height = 0.17 * macro + 0.19 * fine + 0.64 * chips
        loam = np.array([0.47, 0.32, 0.21]) * (0.75 + fine * 0.36)[..., None]
        stones = np.array([0.59, 0.49, 0.39]) * (0.70 + macro * 0.35 + fine * 0.12)[..., None]
        coverage = np.clip(chips * 3, 0, 1)[..., None]
        color = loam * (1 - coverage) + stones * coverage
        rough = 0.92 - chips * 0.22
    normal = maps.normal_from_height(height * (0.047 if stone else 0.036), 2.75 / size)
    ao = maps.occlusion_from_height(height)
    return {"albedo_height": maps.to_bytes(np.dstack((color, height))),
            "normal": maps.to_bytes(normal * 0.5 + 0.5),
            "orm": maps.to_bytes(np.stack((ao, rough, np.zeros_like(ao)), axis=-1))}


def publish():
    from .build import publish as publish_images
    rng = np.random.default_rng(904226)
    layers = [layer(rng, 512, stone) for stone in (True, False)]
    images = {key: maps.stack([item[key] for item in layers]) for key in layers[0]}
    records = publish_images("stone", images)
    manifest = {"seed": 904226, "layer_order": ["bedded_rock", "nest_gravel"], "tiling_m": 2.75,
                "files": records}
    path = Path(__file__).resolve().parents[3] / "assets/terrain/STONE/manifest.json"
    path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    publish()
