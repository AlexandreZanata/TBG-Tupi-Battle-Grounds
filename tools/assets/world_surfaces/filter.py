"""Build offline role-aware RGBA8 mip tails from original, unmodified material maps."""
import numpy as np
from PIL import Image


def byte(values):
    return np.rint(np.clip(values, 0, 1) * 255).astype(np.uint8)


def resample(array, size):
    """Box-integrate scalar data over the same normalized UV footprint at every size."""
    if array.shape[:2] == (size[1], size[0]):
        return array
    if array.ndim == 3:
        return np.stack([resample(channel, size) for channel in array.transpose(2, 0, 1)], axis=2)
    return np.asarray(Image.fromarray(array).resize(size, Image.Resampling.BOX))


def sizes(image):
    h, w = image.shape[:2]
    while max(w, h) > 1:
        w, h = max(1, w // 2), max(1, h // 2)
        yield w, h


def decode_srgb(rgb):
    return np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)


def encode_srgb(rgb):
    return np.where(rgb <= 0.0031308, 12.92 * rgb, 1.055 * rgb ** (1.0 / 2.4) - 0.055)


def preserve_coverage(alpha, cutoff, desired):
    """Choose the gain that best preserves area above alphaTest after RGBA8 quantization."""
    if not 0 < cutoff <= 1 or not 0 < desired < 1:
        return alpha
    threshold = int(np.ceil(255 * cutoff))
    source = byte(alpha)
    counts = np.bincount(source.ravel(), minlength=256)
    # A binary uniform mip can only approximate coverage to within one texel.
    retained = np.cumsum(counts[::-1])[::-1]
    split = min(range(1, 256), key=lambda q: (abs(retained[q] - desired * source.size), abs(q - threshold)))
    return np.clip(alpha * ((threshold - 0.499) / max(0.5, split - 0.499)), 0, 1)


def fringe_color(rgb, opacity):
    """Extend leaf pigment into two transparent neighbors for trilinear edge samples."""
    valid = opacity > 0.001
    if valid.all() or not valid.any():
        return rgb
    color = rgb.copy()
    for _ in range(2):
        padded = np.pad(color * valid[:, :, None], ((1, 1), (1, 1), (0, 0)))
        mask = np.pad(valid.astype(np.float32), 1)
        count = np.zeros(valid.shape, np.float32)
        acc = np.zeros(color.shape, np.float32)
        height, width = valid.shape
        for y, x in ((0, 1), (1, 0), (1, 2), (2, 1)):
            count += mask[y:y + height, x:x + width]
            acc += padded[y:y + height, x:x + width]
        fringe = ~valid & (count > 0)
        color[fringe] = acc[fringe] / count[fringe, None]
        valid |= fringe
    return color


def colors(base, cutoff):
    rgb = decode_srgb(base[:, :, :3])
    a = base[:, :, 3]
    coverage = np.mean(a >= cutoff) if cutoff else 0
    if cutoff:
        rgb = rgb * a[:, :, None]
    for size in sizes(base):
        a, rgb = resample(a, size), resample(rgb, size)
        if cutoff:
            filtered = rgb / np.maximum(a[:, :, None], 1e-8)
            filtered = fringe_color(filtered, a)
            opacity = preserve_coverage(a, cutoff, coverage)
        else:
            filtered, opacity = rgb, a
        yield byte(np.dstack([encode_srgb(filtered), opacity]))


def normals(base, scale=1.0):
    vectors = (base[:, :, :3] * 2 - 1).copy()
    vectors[:, :, :2] *= scale
    return vectors / np.maximum(np.linalg.norm(vectors, axis=2, keepdims=True), 1e-8)


def normal_tail(base):
    vectors = normals(base)
    alpha = base[:, :, 3]
    for size in sizes(base):
        vectors, alpha = resample(vectors, size), resample(alpha, size)
        length = np.linalg.norm(vectors, axis=2, keepdims=True)
        unit = vectors / np.maximum(length, 1e-8)
        unit[length[:, :, 0] < 1e-8] = (0, 0, 1)
        yield byte(np.dstack([unit * 0.5 + 0.5, alpha]))


def packed(base, normal=None, scale=1.0, roughness_factor=1.0):
    # Average GGX alpha squared. Keep inputs uncorrected between levels so variance
    # from the absolute normal footprint is added once, even when ORM and normal differ in size.
    data = base.copy()
    data[:, :, 1] **= 4
    directions = normals(normal, scale) if normal is not None else None
    for size in sizes(base):
        data = resample(data, size)
        adjusted = data.copy()
        microvariance = 0
        if directions is not None:
            # A roughness map can have higher resolution than its normal map.
            # Never magnify and cache the normals for subsequent reductions.
            if size[0] <= directions.shape[1] and size[1] <= directions.shape[0]:
                directions = resample(directions, size)
                mean = directions
            else:
                mean = resample(directions, size)
            length = np.clip(np.linalg.norm(mean, axis=2), 1e-5, 1)
            microvariance = (1 - length) / length
        if roughness_factor > 0:
            adjusted[:, :, 1] = (data[:, :, 1] + microvariance / roughness_factor ** 4) ** 0.25
        else:
            adjusted[:, :, 1] = data[:, :, 1] ** 0.25
        yield byte(adjusted)


def linear(base):
    data = base
    for size in sizes(base):
        data = resample(data, size)
        yield byte(data)
