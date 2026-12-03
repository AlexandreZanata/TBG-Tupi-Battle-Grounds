"""Finish the dry scale field in baked raptor maps at their shipped texel size."""

import numpy as np


def _smooth(field):
    # Two separable binomial passes cover two texels, inside the existing UV gutter.
    for axis in (0, 1):
        pads = [(0, 0)] * field.ndim
        pads[axis] = (2, 2)
        padded = np.moveaxis(np.pad(field, pads, mode="edge"), axis, 0)
        length = field.shape[axis]
        filtered = (padded[:length] + padded[4:4 + length]
                    + 4 * (padded[1:1 + length] + padded[3:3 + length])
                    + 6 * padded[2:2 + length]) / 16
        field = np.moveaxis(filtered, 0, axis)
    return field


def _dry_weight(roughness):
    # The original bake reserves 0.24–0.35 for the mouth, claws and teeth.
    weight = np.clip((roughness - 0.40) / 0.10, 0.0, 1.0)
    return weight * weight * (3 - 2 * weight)


def finish(color, normal, orm):
    """Preserve pigment markings, broad folds and wet tissue while softening dry scale edges."""
    roughness = orm[..., 1]
    dry = _dry_weight(roughness)
    scale = color.shape[0] // orm.shape[0]
    weight = np.repeat(np.repeat(dry, scale, axis=0), scale, axis=1)[..., None]
    coverage = np.maximum(_smooth(weight), 1e-6)

    pigment = color[..., :3]
    local_color = _smooth(pigment * weight) / coverage
    pigment += weight * 0.53 * (local_color - pigment)

    tangent = normal[..., :3] * 2 - 1
    local_normal = _smooth(tangent * weight) / coverage
    softened = 0.32 * tangent + 0.68 * local_normal
    softened[..., :2] *= 0.70
    softened /= np.maximum(np.linalg.norm(softened, axis=-1, keepdims=True), 1e-6)
    normal[..., :3] += weight * ((softened * 0.5 + 0.5) - normal[..., :3])
    roughness += dry * 0.32 * np.maximum(0.0, 0.89 - roughness)
