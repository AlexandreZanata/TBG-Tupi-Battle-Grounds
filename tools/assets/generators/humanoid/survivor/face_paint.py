"""Facial pigments, hairs and microrelief on the canonical face chart (the `face` tile of the atlas).

Texel coordinates are the canonical head's (`head.CANONICAL`): `x` and `z` are meters on that head, so a
brow, a fold or the lash line stays on its feature whatever shape a recipe gives the face.
"""

from functools import lru_cache

import numpy as np

from . import beard as facial_hair, complexion, hair as scalp, head

# Average radius of the face around the chart's vertical axis, to turn chart angles into meters.
FACE_RADIUS = 0.09
GREY = np.array([0.60, 0.58, 0.55])
# Cheek paint strength per outfit: the explorer and scout wear urucum stripes, the farm workers a trace.
# Outfit 6 (the Living Identity canonical) paints none: paint, freckles, brows and hair are overlay layers.
PAINT = (0.28, 0.0, 0.24, 0.0, 0.10, 0.0, 0.0)
# Ear flush of the bare canonical: centre (head angle, height) and radii (radians, metres) on the chart.
EAR_FLUSH = (np.radians(80.0), 1.645, np.radians(13.0), 0.032)


@lru_cache(maxsize=1)
def _margins():
    return head.lid_margins()


def _lash_line(u, v):
    """Distance in meters from each texel to the upper and the lower lid margin, and to the inner corner."""
    upper = np.full(u.shape, 1.0)
    lower = np.full(u.shape, 1.0)
    corner = np.full(u.shape, 1.0)
    scale = np.array([2 * np.pi * FACE_RADIUS, 0.255])
    for margin in _margins():
        # Only texels within a few millimeters of the eye need the distance.
        near = (np.abs(u - margin[:, 0].mean()) < 0.06) & (np.abs(v - margin[:, 1].mean()) < 0.06)
        points = np.stack((u[near], v[near]), axis=1) * scale
        ring = margin[:, :2] * scale
        a, b = ring, np.roll(ring, -1, axis=0)
        top = (margin[:, 2] > 0.5) & (np.roll(margin[:, 2], -1) > 0.5)
        bottom = (margin[:, 2] < 0.5) & (np.roll(margin[:, 2], -1) < 0.5)
        # Distance from every texel to every margin segment.
        ab = b - a
        t = np.clip(((points[:, None, :] - a) * ab).sum(-1) / np.maximum((ab * ab).sum(-1), 1e-12), 0, 1)
        d = np.linalg.norm(points[:, None, :] - (a + t[..., None] * ab), axis=-1)
        upper[near] = np.minimum(upper[near], d[:, top].min(axis=-1))
        lower[near] = np.minimum(lower[near], d[:, bottom].min(axis=-1))
        inner = np.argmin(np.abs(margin[:, 0] - 0.5))
        corner[near] = np.minimum(corner[near], np.linalg.norm(points - ring[inner], axis=-1))
    return upper, lower, corner


def _beard(base, relief, rough, x, z, theta, stipple, anatomy, ink, tint):
    """The groomed beard's hair, drawn on the face chart that the beard slab shares (survivor.beard).

    Clumps of hair about a millimetre wide run down the cheeks and curl under the chin; where the slab
    thins to its border the same hair carries on over the skin."""
    length = facial_hair.amount(anatomy)
    if length <= 0:
        return base, relief, rough
    cover = facial_hair.mask(x, 0.004 - 0.086 * np.cos(theta), z)
    strands = np.sin(2 * np.pi * (x / 0.0011 + 0.35 * np.sin(z / 0.0035 + x / 0.004)))
    breaks = np.sin(2 * np.pi * (z / 0.0062 + 0.5 * np.sin(x / 0.0021)))
    fiber = np.clip((0.5 + 0.5 * strands) * (0.72 + 0.28 * breaks) + 0.18 * stipple, 0, 1)
    alpha = cover * min(1.0, 0.55 + 0.6 * length) * (0.78 + 0.22 * fiber)
    base = tint(base, np.clip(alpha, 0, 0.97), np.asarray(ink) * (0.72 + 0.56 * fiber[..., None]))
    relief = relief + cover * length * 0.9 * fiber
    rough = rough + 0.12 * cover
    return base, relief, rough


def _ear_flush(theta, z):
    """The bare canonical's ear (head angle about 80 degrees, 1.64 m), faded over a third of its size."""
    reach = np.hypot((np.abs(theta) - EAR_FLUSH[0]) / EAR_FLUSH[2], (z - EAR_FLUSH[1]) / EAR_FLUSH[3])
    inside = np.clip((1.3 - reach) / 0.3, 0, 1)
    return inside * inside * (3 - 2 * inside)


def _hair_tone(a, anatomy):
    """Hair, brow and stubble pigment, greying from the age of about 50 (recipe `age` 0.55)."""
    hair = np.array([a["hair_" + ch] for ch in "rgb"])
    grey = np.clip((anatomy.get("age", 0.35) - 0.55) / 0.45, 0, 1)
    return hair, grey


def paint(u, v, a, anatomy, seed, skin, base, relief, rough, stipple, broad):
    def tint(base, mask, ink):
        return base * (1 - mask[..., None]) + np.asarray(ink) * mask[..., None]

    female = anatomy.get("female", 0.0)
    age = anatomy.get("age", 0.35)
    outfit = int(a["outfit"])
    bare = outfit == 6
    hair, grey = _hair_tone(a, anatomy)
    z = 1.50 + 0.255 * v
    theta = (u - 0.5) * 2 * np.pi
    x = 0.086 * np.sin(theta)
    front = np.clip(np.cos(theta) * 2, 0, 1)

    def gauss(cx, cz, dx, dz):
        return np.exp(-(((abs(x) - cx) / dx) ** 2) - ((z - cz) / dz) ** 2) * front

    # Nostrils, a warm flush over the cheeks and nose, and shade in the eye sockets that deepens with age.
    base = tint(base, 0.66 * gauss(0.009, 1.626, 0.004, 0.0018), skin * np.array([0.35, 0.27, 0.24]))
    base = tint(base, (0.16 + 0.05 * female) * gauss(0.043, 1.635, 0.020, 0.016), skin * np.array([1.14, 0.77, 0.72]))
    base = tint(base, 0.10 * gauss(0.0, 1.628, 0.008, 0.010), skin * np.array([1.10, 0.80, 0.76]))
    base = tint(base, (0.25 + 0.14 * age) * gauss(0.030, 1.659, 0.020, 0.011), skin * np.array([0.65, 0.53, 0.46]))
    base = tint(base, 0.18 * age * gauss(0.029, 1.645, 0.014, 0.004), skin * np.array([0.70, 0.56, 0.52]))
    # Ears: thin skin over cartilage reads redder and a little smoother than the cheek.
    ear = np.clip((np.abs(np.sin(theta)) - 0.86) / 0.10, 0, 1) * np.clip((z - 1.622) / 0.008, 0, 1)
    ear *= np.clip((1.712 - z) / 0.010, 0, 1) * (np.cos(theta) > -0.45)
    if bare:
        # No hair hides the temple on the bare canonical: flush the ear alone, with a soft rim.
        ear = _ear_flush(theta, z)
    base = tint(base, 0.24 * ear, skin * np.array([1.12, 0.72, 0.66]))
    rough -= 0.05 * ear

    melanin = np.clip((broad + 0.5 * np.sin(u * 90 + v * 63)) * 0.6 + 0.36, 0, 1)
    freckles = np.clip((np.sin(u * 692 + 4 * np.sin(v * 51)) * np.cos(v * 519 + np.sin(u * 91)) - 0.74) * 4, 0, 1)
    base = tint(base, 0.30 * melanin * freckles * gauss(0.044, 1.639, 0.03, 0.022) * (not bare), skin * (0.69, 0.54, 0.45))
    # Sun-worn skin collects broad, uneven lentigines over the cheekbones and temples.
    spots = np.clip((np.sin(u * 211 + 3 * np.sin(v * 37)) * np.cos(v * 173 + 2 * np.sin(u * 53)) - 0.55) * 3, 0, 1)
    base = tint(base, 0.22 * age * spots * gauss(0.050, 1.660, 0.030, 0.040) * (not bare), skin * (0.70, 0.56, 0.46))

    # The bare identity canonical takes no image input (ART-016-I06): its microtexture is procedural.
    texture = complexion.procedural_detail(u, v, front, seed) if bare else complexion.skin_detail(u, v, front, seed)
    pores = texture.mean(axis=2)
    base *= 1 + (0.68 - 0.12 * female + 0.10 * age) * texture
    # Oil gathers on the forehead and nose (the T-zone); cheeks and the eye area are drier.
    t_zone = gauss(0.0, 1.700, 0.026, 0.020) + gauss(0.0, 1.636, 0.009, 0.020)
    rough += (0.22 - 0.04 * female) * pores - 0.07 * t_zone + 0.03 * gauss(0.045, 1.625, 0.020, 0.020)
    relief += (3.0 - 0.6 * female + 0.8 * age) * pores

    brows = complexion.brow(x, z, front, seed, female) * (not bare)
    # Brows grey later and less than the scalp.
    brow_ink = hair * 1.28 * (1 - 0.4 * grey) + GREY * 0.4 * grey
    base = tint(base, brows, brow_ink)
    rough += 0.09 * brows
    edge = scalp.hairline(theta, outfit, female)
    # Short hairs in small irregular tufts rather than regular combed stripes.
    follicles = 0.44 + 0.22 * np.sin(390 * theta + 620 * (z - edge) + 1.3 * np.sin(91 * theta)) + 0.20 * stipple
    scalp_ink = hair * 1.18 * (1 - 0.55 * grey) + GREY * 0.55 * grey
    if bare:
        pass
    elif outfit not in (1, 3, 5):
        # Fine short hairs graduate from exposed skin into the opaque locks over a few millimetres, sparse
        # at the very edge: a dense painted band under the shell would read as the rim of a cap.
        coverage = np.clip((z - edge + 0.005) / 0.011, 0, 1) ** 1.5 * np.clip((1.76 - z) / 0.01, 0, 1)
        base = tint(base, np.clip(coverage * (0.50 + 0.40 * follicles), 0, 0.88), scalp_ink)
    else:
        # Under headwear, cropped hair still shows at the temples, above the ears and at the nape.
        sides = np.clip((np.abs(np.sin(theta)) - 0.45) / 0.2, 0, 1) + np.clip(-np.cos(theta) * 2, 0, 1)
        coverage = np.clip((z - edge + 0.006) / 0.012, 0, 1) * np.clip(sides, 0, 1) * (1 - ear)
        base = tint(base, np.clip(coverage * (0.50 + 0.38 * follicles), 0, 0.86), scalp_ink)

    # Fine lines under the eyes, then the folds that expression and years carve.
    crease = gauss(0.031, 1.648, 0.021, 0.005) * np.maximum(0, np.sin(1300 * (z + 0.08 * abs(x))))
    lines = 0.15 + 0.85 * age
    relief -= 0.12 * lines * crease
    base = tint(base, 0.11 * lines * crease, skin * (0.63, 0.55, 0.50))
    folds = complexion.folds(x, z, front, np.clip((age - 0.25) / 0.6, 0, 1), -anatomy.get("brow_set", 0.0))
    relief -= 1.6 * folds
    base = tint(base, 0.20 * folds, skin * (0.62, 0.50, 0.45))

    # Lash lines: the upper margin carries dense dark lashes, the lower a fainter row over a moist rim.
    upper, lower, corner = _lash_line(u, v)
    lash = np.exp(-((np.maximum(upper - 0.0003, 0) / 0.0007) ** 2))
    base = tint(base, (0.78 - 0.18 * grey) * lash, hair * 0.55)
    rough -= 0.10 * lash
    rim = np.exp(-((lower / 0.0006) ** 2))
    base = tint(base, 0.30 * rim, skin * np.array([0.92, 0.62, 0.58]))
    base = tint(base, 0.22 * np.exp(-((np.maximum(lower - 0.0009, 0) / 0.0005) ** 2)), hair * 0.7)
    rough -= 0.30 * rim
    # The caruncle in the inner corner is wet pink tissue.
    caruncle = np.exp(-((corner / 0.0016) ** 2))
    base = tint(base, 0.62 * caruncle, skin * np.array([1.05, 0.55, 0.52]))
    rough -= 0.38 * caruncle

    beard = front * (
        0.72 * gauss(0.045, 1.576, 0.024, 0.027)
        + 0.64 * gauss(0.018, 1.558, 0.027, 0.017)
        + 0.34 * gauss(0.059, 1.606, 0.014, 0.029)
    )
    density = 0.13 * anatomy.get("stubble", 1.0) * (1 - female)
    grain = np.maximum(0, stipple - 0.12) * 1.8
    stubble_ink = hair * 1.1 * (1 - 0.65 * grey) + GREY * 0.65 * grey
    base = tint(base, np.clip(density * beard * (0.36 + grain), 0, 0.8), stubble_ink)
    base, relief, rough = _beard(base, relief, rough, x, z, theta, stipple, anatomy, stubble_ink, tint)
    # Pigment follows the cheekbone, narrower and less saturated near the nose.
    stripe = gauss(0.049, 1.635, 0.016, 0.0036) * (0.64 + 0.36 * (0.5 + 0.5 * np.sin(x * 44 * 2 * np.pi))) * front
    base = tint(base, PAINT[outfit] * stripe, np.array([a["paint_" + ch] for ch in "rgb"]))
    rough -= 0.065 * gauss(0, 1.63, 0.020, 0.018)
    # Weathered skin loses a little saturation and evenness.
    mean = base.mean(axis=-1, keepdims=True)
    base = base + (mean - base) * (0.10 * age)
    return base, relief, rough
