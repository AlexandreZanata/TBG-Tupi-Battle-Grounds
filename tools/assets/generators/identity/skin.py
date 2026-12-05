"""One skin from scalp to toes on the canonical atlas (ART-016).

The atlas has two skin sources. The body is a Cycles bake of the sculpt at an even roughness of 0.66. The
head, hand and ear patches are painted tiles: a stippled albedo with broad blotches and a blotchy
roughness near 0.60. Where the head patch meets the neck that reads as a head set on another body, a
shinier, cloudier, grainier skin above a duller one, along the patch's jagged edge.

This pass keeps every feature and gives both sources one surface (measured on skin texels only, with a
normalised blur so cloth and gaps never count: luminance grain finer than 3 texels is 2.9 % on the body
and 5.5 % on the head tile):

- the patch tiles' fine stipple drops to the body's level;
- every skin texel of the patch tiles takes the body's roughness level, keeping only fine variation;
- the head tile's broad blotches fade outside the face, whose painted features stay as they are;
- thin dark lines and specks in the head tile's occlusion close (a small grey dilation).

Positions, UVs, normals and the index order never change, so the layout hash holds.
"""

import numpy as np

from . import seam

# Patch stipple: share of the luminance finer than this blur (texels) that the patch tiles keep.
GRAIN_KEEP = 0.5
GRAIN_SIGMA_PX = 2.0
# Patch roughness: share of the variation finer than this blur kept around the body's level.
ROUGH_DETAIL_KEEP = 0.4
ROUGH_SIGMA_PX = 8.0
# Head blotches: variation between these scales (metres on the chart) keeps this share.
BLOTCH_KEEP = 0.35
BLOTCH_SIGMA_M = (0.010, 0.060)
# The face keeps its painted features: blotches fade fully beyond these head angles from the front, and
# above the brows or below the chin (reference heights, metres, each with its fade).
FACE_ANGLES = (np.radians(45.0), np.radians(80.0))
FACE_HEIGHTS = ((1.535, 1.555), (1.695, 1.715))
OCCLUSION_CLOSE_PX = 2
SKIN = 0.5


def _gaussian(a, sigma):
    """About a Gaussian blur (three box passes per axis), edges clamped."""
    radius = max(1, int(round(sigma)))
    for axis in (0, 1):
        for _ in range(3):
            a = seam._box(a, radius, axis, wrap=False)
    return a


def _normalised(values, weight, sigma):
    """Blur of `values` over the texels `weight` selects only (normalised convolution)."""
    w = weight[..., None] if values.ndim == 3 else weight
    return _gaussian(values * w, sigma) / np.maximum(_gaussian(w, sigma), 1e-4)


def _skin(mask):
    """Bare skin weight from the tint mask: skin, not iris, lips or scalp."""
    return np.clip(mask[..., 0], 0, 1) * (1 - mask[..., 1]) * (1 - mask[..., 2])


def soften_grain(colour, skin):
    """Bring the patch tiles' fine stipple down to the body bake's level (stored sRGB in and out)."""
    cols = colour.shape[1] // 2
    patch = seam.srgb_to_linear(colour[:, cols:, :3])
    weight = skin[:, cols:]
    low = _normalised(patch, weight, GRAIN_SIGMA_PX)
    soft = low + GRAIN_KEEP * (patch - low)
    blend = np.clip((weight - SKIN) / (1 - SKIN), 0, 1)[..., None]
    out = colour.copy()
    out[:, cols:, :3] = seam.linear_to_srgb(patch + blend * (soft - patch))
    return out


def body_roughness(orm, skin):
    """Median roughness of the body bake's bare skin."""
    cols = orm.shape[1] // 2
    chosen = skin[:, :cols] > 0.95
    return float(np.median(orm[:, :cols, 1][chosen]))


def level_roughness(orm, skin, level):
    """Patch tiles' skin roughness at the body's level, keeping only fine variation."""
    cols = orm.shape[1] // 2
    rough = orm[:, cols:, 1]
    weight = skin[:, cols:]
    low = _normalised(rough, weight, ROUGH_SIGMA_PX)
    levelled = level + ROUGH_DETAIL_KEEP * (rough - low)
    blend = np.clip((weight - SKIN) / (1 - SKIN), 0, 1)
    out = orm.copy()
    out[:, cols:, 1] = np.clip(rough + blend * (levelled - rough), 0, 1)
    return out


def _dilate(a, radius):
    out = a.copy()
    for dy in range(-radius, radius + 1):
        for dx in range(-radius, radius + 1):
            out = np.maximum(out, np.roll(np.roll(a, dy, axis=0), dx, axis=1))
    return out


def close_occlusion(orm, skin):
    """Close thin dark lines and specks in the head tile's occlusion; broad cavities keep theirs."""
    region, _angle, _height = seam.face_tile(orm.shape)
    occlusion = orm[region][..., 0]
    closed = _dilate(occlusion, OCCLUSION_CLOSE_PX)
    # A dilation shrinks every dark area; re-open by the same radius so only the thin ones vanish.
    opened = -_dilate(-closed, OCCLUSION_CLOSE_PX)
    blend = np.clip((skin[region] - SKIN) / (1 - SKIN), 0, 1)
    out = orm.copy()
    out[region + (0,)] = occlusion + blend * (opened - occlusion)
    return out


def fade_blotches(colour, skin):
    """Fade the head tile's broad blotches on the scalp, the sides, the nape and the neck."""
    region, angle, height = seam.face_tile(colour.shape)
    tile = seam.srgb_to_linear(colour[region][..., :3])
    rows, cols = tile.shape[:2]
    scale = (cols / seam.CHART_WIDTH_M, rows / seam.CHART_HEIGHT_M)
    near, far = (seam.blur(tile, sigma * scale[0], sigma * scale[1]) for sigma in BLOTCH_SIGMA_M)
    flat = tile * (far / np.maximum(near, 1e-4)) ** (1 - BLOTCH_KEEP)
    (chin, chin_fade), (brow, brow_fade) = FACE_HEIGHTS
    outside = np.maximum.reduce((
        seam._smoothstep((np.abs(angle) - FACE_ANGLES[0]) / (FACE_ANGLES[1] - FACE_ANGLES[0])),
        seam._smoothstep((chin_fade - height) / (chin_fade - chin)),
        seam._smoothstep((height - brow) / (brow_fade - brow)),
    ))
    blend = (np.clip((skin[region] - SKIN) / (1 - SKIN), 0, 1) * outside)[..., None]
    out = colour.copy()
    out[region + (slice(0, 3),)] = seam.linear_to_srgb(tile + blend * (flat - tile))
    return out


def unify(colour, orm, mask):
    """The unified colour and ORM atlases (bottom-up, stored values); `mask` is the tint mask."""
    skin = _skin(mask)
    colour = fade_blotches(soften_grain(colour, skin), skin)
    orm = level_roughness(orm, skin, body_roughness(orm, skin))
    return colour, close_occlusion(orm, skin)


def _image(body, key):
    """The body material's `<key>_survivor` atlas image."""
    for node in body.active_material.node_tree.nodes:
        image = getattr(node, "image", None)
        if image is not None and image.name.split(".")[0] == f"{key}_survivor":
            return image
    raise LookupError(f"no {key}_survivor image on {body.name}")


def _pixels(image):
    cols, rows = image.size
    data = np.empty(rows * cols * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    return data.reshape(rows, cols, 4)


def _store(image, pixels):
    image.pixels.foreach_set(np.ascontiguousarray(pixels, dtype=np.float32).ravel())
    image.update()
    # The exporter writes packed images from their packed bytes: repack the edited pixels.
    image.pack()


def apply(body, mask):
    """Unify the body material's colour and ORM atlases in place; `mask` is the tint mask (bottom-up)."""
    colour_image, orm_image = _image(body, "color"), _image(body, "orm")
    colour, orm = unify(_pixels(colour_image), _pixels(orm_image), mask)
    _store(colour_image, colour)
    _store(orm_image, orm)
