"""One shared, tileable PBR trim atlas for every Ancestral Arena piece (ART-009).

Painted with NumPy from a fixed kit seed, so all pieces embed identical pixels. Rows are
stored bottom-up (Blender's pixel order); `REGIONS` gives (u0, v0, u1, v1) per surface.
Masonry regions tile seamlessly and represent `TILE_M` metres, so builders map world
lengths straight onto them. Fire and ember regions also write the emission map.
"""

from math import tau

import numpy as np

KIT_SEED = 7040
SIZE = 1024
REGIONS = {
    "ashlar": (0.0, 0.5, 0.5, 1.0),
    "basalt": (0.5, 0.75, 0.75, 1.0),
    "frieze": (0.75, 0.75, 1.0, 1.0),
    "timber": (0.5, 0.5, 0.625, 0.75),
    "planks": (0.625, 0.5, 0.75, 0.75),
    "bone": (0.75, 0.5, 0.875, 0.75),
    "iron": (0.875, 0.5, 1.0, 0.625),
    "bronze": (0.875, 0.625, 1.0, 0.75),
    "paving": (0.0, 0.25, 0.25, 0.5),
    "carved": (0.25, 0.25, 0.5, 0.5),
    "banner_ochre": (0.5, 0.25, 0.625, 0.5),
    "banner_madder": (0.625, 0.25, 0.75, 0.5),
    "banner_teal": (0.75, 0.25, 0.875, 0.5),
    "hide": (0.875, 0.25, 1.0, 0.5),
    "shadow": (0.0, 0.0, 0.125, 0.25),
    "fire": (0.125, 0.0, 0.25, 0.25),
    "ember": (0.25, 0.0, 0.375, 0.25),
    "rope": (0.375, 0.0, 0.5, 0.25),
    "thatch": (0.5, 0.0, 0.625, 0.25),
    "cloth": (0.625, 0.0, 0.75, 0.25),
    "soot": (0.75, 0.0, 0.875, 0.25),
    "sand": (0.875, 0.0, 1.0, 0.25),
}
# World metres one region spans (u and v) when a builder maps lengths onto it.
TILE_M = {"ashlar": 4.0, "basalt": 2.0, "frieze": 2.0, "paving": 3.0, "carved": 2.0, "sand": 2.0,
          "shadow": 2.0, "planks": 2.0, "timber": 2.0, "thatch": 2.0, "hide": 2.0, "soot": 1.0}
GLOWING = ("fire", "ember")


def _linear(rgb):
    c = np.asarray(rgb, dtype=float) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def _pnoise(rng, h, w, cy, cx):
    """Periodic value noise with (cy, cx) cells: tiles seamlessly in both directions."""
    grid = rng.random((cy, cx))
    ty, tx = np.arange(h) * cy / h, np.arange(w) * cx / w
    iy, ix = ty.astype(int), tx.astype(int)
    fy, fx = ty - iy, tx - ix
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    a = grid[iy % cy][:, ix % cx] * (1 - fx) + grid[iy % cy][:, (ix + 1) % cx] * fx
    b = grid[(iy + 1) % cy][:, ix % cx] * (1 - fx) + grid[(iy + 1) % cy][:, (ix + 1) % cx] * fx
    return a * (1 - fy)[:, None] + b * fy[:, None]


def _fbm(rng, h, w, cells, octaves=4):
    out, amp, total = np.zeros((h, w)), 1.0, 0.0
    for i in range(octaves):
        c = cells * 2 ** i
        out += amp * _pnoise(rng, h, w, max(2, int(c * h / max(h, w)) or 2), max(2, int(c)))
        total += amp
        amp *= 0.5
    return out / total


def _blocks(rng, h, w, courses, lengths, stagger=True):
    """Course/block ids, distance to the nearest joint (px) for a seamless masonry bond."""
    v, u = np.mgrid[0:h, 0:w]
    edges = np.concatenate(([0], np.cumsum(courses)))
    edges = (edges / edges[-1] * h).round().astype(int)
    block = np.zeros((h, w), dtype=int)
    joint = np.full((h, w), 1e9)
    bid = 0
    for k in range(len(courses)):
        r0, r1 = edges[k], edges[k + 1]
        cuts, x = [0.0], 0.0
        while True:
            step = rng.uniform(*lengths)
            if x + step > 1.0 - lengths[0] * 0.6:
                break
            x += step
            cuts.append(x)
        cuts = np.array(cuts)
        shift = rng.uniform(0, 1) if stagger and k % 2 else 0.0
        uu = ((u[r0:r1] / w) - shift) % 1.0
        idx = np.searchsorted(cuts, uu, side="right") - 1
        block[r0:r1] = bid + idx
        bid += len(cuts)
        left = (uu - cuts[idx]) * w
        right = (np.append(cuts[1:], 1.0)[idx] - uu) * w
        vv = v[r0:r1]
        joint[r0:r1] = np.minimum.reduce([left, right, (vv - r0).astype(float), (r1 - 1 - vv).astype(float)])
    return block, joint


class Canvas:
    def __init__(self, size=SIZE, regions=None):
        self.size = size
        self.regions = regions or REGIONS
        self.color = np.zeros((size, size, 3))
        self.height = np.zeros((size, size))
        self.rough = np.full((size, size), 0.8)
        self.metal = np.zeros((size, size))
        self.ao = np.ones((size, size))
        self.glow = np.zeros((size, size, 3))
        self.strength = np.ones((size, size))

    def window(self, name):
        u0, v0, u1, v1 = self.regions[name]
        s = self.size
        return slice(int(v0 * s), int(v1 * s)), slice(int(u0 * s), int(u1 * s))

    def put(self, name, color, height, rough, metal=0.0, ao=None, strength=1.0):
        rows, cols = self.window(name)
        self.color[rows, cols] = color
        self.height[rows, cols] = height
        self.rough[rows, cols] = rough
        self.metal[rows, cols] = metal
        self.ao[rows, cols] = 1.0 if ao is None else ao
        self.strength[rows, cols] = strength

    def shape(self, name):
        rows, cols = self.window(name)
        return rows.stop - rows.start, cols.stop - cols.start


def _masonry(cv, rng, name, base, courses, lengths, tone=0.09, joint_px=3.0, cells=6, chip=1.0, streaks=0.0):
    h, w = cv.shape(name)
    block, joint = _blocks(rng, h, w, courses, lengths)
    ids = np.unique(block)
    shade = dict(zip(ids, rng.normal(1.0, tone, len(ids))))
    warm = dict(zip(ids, rng.normal(0.0, 0.035, len(ids))))
    lum = np.vectorize(shade.get)(block)
    hue = np.vectorize(warm.get)(block)
    grain = _fbm(rng, h, w, cells)
    fine = _pnoise(rng, h, w, h // 6, w // 6)
    pits = (_pnoise(rng, h, w, h // 10, w // 10) > 0.83) * 0.5
    # Chipped arrises: the joint distance wanders so no block edge is ruler-straight.
    joint = joint + (_pnoise(rng, h, w, h // 12, w // 12) - 0.5) * joint_px * 2.2 * chip
    bevel = np.clip(joint / (joint_px * 2.4), 0, 1) ** 0.6
    mortar = joint < joint_px
    color = _linear(base)[None, None, :] * (lum * (0.82 + 0.3 * grain) * (0.93 + 0.1 * fine))[..., None]
    color[..., 0] *= 1 + hue
    color[..., 2] *= 1 - hue
    color *= (0.72 + 0.28 * bevel)[..., None]
    color = np.where(mortar[..., None], _linear((118, 104, 86)) * (0.8 + 0.3 * grain[..., None]), color)
    color *= (1 - 0.35 * pits)[..., None]
    if streaks:
        # Rain-washed weathering: tall periodic streaks darken and cool the stone.
        wash = _pnoise(rng, h, w, 2, 18) * _pnoise(rng, h, w, 3, 7)
        color *= (1 - streaks * np.clip(wash - 0.15, 0, 1))[..., None]
    height = np.where(mortar, -0.6, 0.55 * bevel + 0.25 * grain + 0.08 * fine - 0.3 * pits)
    rough = np.clip(0.82 + 0.1 * (1 - grain) + 0.08 * mortar, 0, 1)
    ao = np.clip(0.55 + 0.45 * bevel, 0, 1)
    cv.put(name, color, height, rough, 0.0, ao)


def _frieze(cv, rng):
    """Carved band: raised rails, a stepped meander and the claw-sun medallion, worn pigment."""
    h, w = cv.shape("frieze")
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    grain = _fbm(rng, h, w, 5)
    rail = (v < 0.1) | (v > 0.9)
    groove = ((v > 0.1) & (v < 0.135)) | ((v > 0.865) & (v < 0.9))
    cell = (u * 2.0) % 1.0
    left = cell < 0.5
    # Stepped meander in the left half of each 1 m cell (u spans 2 m).
    mu, mv = (cell * 2.0) % 1.0, (v - 0.18) / 0.64
    inside = (mv > 0) & (mv < 1)
    step = np.floor(mu * 4) / 4
    meander = inside & left & ((np.abs(mv - (0.2 + 0.6 * step)) < 0.09) | (np.abs(mu - 0.06) < 0.05)
                               | ((mu > 0.9) & (mv > 0.1)))
    # Claw-sun medallion in the right half: ring and three curved claw slashes.
    cu, cvv = (cell - 0.75) * 2.0 * (w / h) * 0.5, (v - 0.5)
    r = np.sqrt(cu ** 2 + cvv ** 2)
    ring = right = ~left
    ring = right & (np.abs(r - 0.3) < 0.045)
    claws = np.zeros_like(r, dtype=bool)
    for k in (-1, 0, 1):
        claws |= right & (np.abs(cu - 0.09 * k - 0.12 * (cvv + 0.2) ** 2) < 0.028) & (np.abs(cvv) < 0.2)
    raised = rail | meander | ring | claws
    base = _linear((196, 160, 116)) * (0.82 + 0.3 * grain)[..., None]
    paint = np.where((meander | claws)[..., None], _linear((150, 62, 40)), _linear((176, 120, 58)))
    worn = np.clip((grain - 0.38) * 3.0, 0, 1)
    color = np.where(raised[..., None], base, base * 0.62)
    color = np.where((raised & ~rail)[..., None], color * (1 - 0.65 * worn[..., None]) + paint * 0.65 * worn[..., None], color)
    color = np.where(groove[..., None], color * 0.45, color)
    height = 0.8 * raised - 0.5 * groove + 0.2 * grain
    cv.put("frieze", color, height, 0.86 - 0.05 * raised, 0.0, np.where(raised, 1.0, 0.7))


def _banner(cv, rng, name, field, emblem, trim):
    """Woven banner: border stripes, claw-sun emblem and a toothed hem near the bottom."""
    h, w = cv.shape(name)
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    weave = 0.05 * np.cos(tau * u * 60) + 0.05 * np.cos(tau * v * 120)
    grain = _fbm(rng, h, w, 6)
    border = (u < 0.09) | (u > 0.91) | (v > 0.93)
    cu, cvv = (u - 0.5), (v - 0.62) * (h / w) * 0.5
    r = np.sqrt(cu ** 2 + cvv ** 2)
    disc = np.abs(r - 0.27) < 0.05
    rays = (r > 0.33) & (r < 0.42) & (np.cos(np.arctan2(cvv, cu) * 8) > 0.55)
    claws = np.zeros_like(r, dtype=bool)
    for k in (-1, 0, 1):
        claws |= (np.abs(cu - 0.09 * k - 0.35 * (cvv + 0.05) ** 2) < 0.03) & (np.abs(cvv) < 0.16)
    teeth = (v > 0.14) & (v < 0.24) & (np.abs(((u * 6) % 1.0) - 0.5) * 0.2 > (v - 0.14) * 0.9)
    stripe = (v > 0.26) & (v < 0.29)
    color = np.ones((h, w, 3)) * _linear(field)
    color = np.where((border | stripe)[..., None], _linear(trim), color)
    color = np.where((disc | rays | claws | teeth)[..., None], _linear(emblem), color)
    color *= (0.85 + 0.2 * grain + weave)[..., None]
    fade = np.clip(1.0 - v * 4.0, 0, 1)  # frayed, darker hem
    color *= (1 - 0.25 * fade)[..., None]
    cv.put(name, color, weave * 2 + 0.2 * grain, 0.9, 0.0, 0.92 + 0.08 * grain)


def _simple(cv, rng, name, base, rough, metal=0.0, cells=5, contrast=0.3, stripes=None):
    h, w = cv.shape(name)
    grain = _fbm(rng, h, w, cells)
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    mod = 1.0 + contrast * (grain - 0.5)
    height = grain * 0.4
    if stripes:
        axis, freq = stripes
        wave = 0.5 + 0.5 * np.sin(tau * (u if axis == "u" else v) * freq + grain * 3)
        mod = mod * (0.85 + 0.25 * wave)
        height = height + 0.4 * wave
    color = _linear(base)[None, None, :] * mod[..., None]
    cv.put(name, color, height, rough, metal, np.clip(0.7 + 0.3 * grain, 0, 1))


def _fire(cv, rng):
    """Flame ramp, white-gold at the bowl to deep red tongues at the tip; the glow follows it."""
    h, w = cv.shape("fire")
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    tongues = _pnoise(rng, h, w, 3, 6)
    heat = np.clip(1.1 - v * 0.95 - 0.4 * tongues * v, 0, 1)
    deep, mid, hot = np.array([0.42, 0.05, 0.01]), np.array([1.0, 0.36, 0.04]), np.array([1.0, 0.86, 0.45])
    k = heat[..., None]
    color = np.where(k < 0.5, deep + (mid - deep) * (k / 0.5), mid + (hot - mid) * ((k - 0.5) / 0.5))
    cv.put("fire", color, 0.0, 0.6)
    rows, cols = cv.window("fire")
    cv.glow[rows, cols] = color * (0.55 + 0.45 * k)


def _ember(cv, rng):
    h, w = cv.shape("ember")
    cracks = np.abs(_pnoise(rng, h, w, 10, 10) - 0.5) < 0.06
    grain = _fbm(rng, h, w, 8)
    coal = _linear((38, 30, 26)) * (0.7 + 0.6 * grain)[..., None]
    hot = np.array([1.0, 0.42, 0.08])
    color = np.where(cracks[..., None], hot, coal)
    cv.put("ember", color, np.where(cracks, -0.4, grain * 0.6), 0.9)
    rows, cols = cv.window("ember")
    cv.glow[rows, cols] = np.where(cracks[..., None], hot * 0.9, hot * 0.05 * grain[..., None])


def _carved(cv, rng):
    """Relief glyph panels: framed 1 m cells alternating spiral, claw-sun and fang-row motifs."""
    h, w = cv.shape("carved")
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    grain = _fbm(rng, h, w, 4)
    cu, cv_ = (u * 2.0) % 1.0, (v * 2.0) % 1.0
    kind = (np.floor(u * 2.0) + np.floor(v * 2.0)) % 2
    frame = (np.minimum.reduce([cu, 1 - cu, cv_, 1 - cv_]) < 0.07)
    x, y = cu - 0.5, cv_ - 0.5
    r, a = np.sqrt(x * x + y * y), np.arctan2(y, x)
    spiral = (kind == 0) & (r < 0.36) & (np.abs(((r - 0.06 * (a / tau)) / 0.06) % 1.0 - 0.5) < 0.2)
    sun = (kind == 1) & (np.abs(r - 0.22) < 0.04)
    rays = (kind == 1) & (r > 0.28) & (r < 0.38) & (np.cos(a * 10) > 0.6)
    claws = np.zeros_like(r, dtype=bool)
    for k in (-1, 0, 1):
        claws |= (kind == 1) & (np.abs(x - 0.07 * k - 0.6 * (y + 0.02) ** 2) < 0.022) & (np.abs(y) < 0.13)
    raised = frame | spiral | sun | rays | claws
    base = _linear((198, 164, 120)) * (0.8 + 0.35 * grain)[..., None]
    color = np.where(raised[..., None], base, base * 0.58)
    ochre = np.clip((grain - 0.45) * 2.5, 0, 1)[..., None]
    color = np.where((sun | claws)[..., None], color * (1 - 0.5 * ochre) + _linear((150, 64, 36)) * 0.5 * ochre, color)
    height = 0.9 * raised + 0.25 * grain
    cv.put("carved", color, height, 0.86, 0.0, np.where(raised, 1.0, 0.62))


def paint():
    """Every region of the shared atlas: (color, normal, orm, glow) float arrays, rows bottom-up."""
    rng = np.random.default_rng(KIT_SEED)
    cv = Canvas()
    _masonry(cv, rng, "ashlar", (200, 168, 126), (0.9, 0.5, 0.7, 0.45, 0.8, 0.6), (0.14, 0.42), tone=0.12,
             joint_px=3.0, chip=0.9, streaks=0.35)
    _masonry(cv, rng, "basalt", (78, 74, 70), (0.6, 0.4, 0.55, 0.45), (0.2, 0.5), tone=0.14, cells=8, chip=1.4)
    _masonry(cv, rng, "paving", (178, 156, 126), (0.34, 0.33, 0.33), (0.2, 0.4), tone=0.12, joint_px=2.5)
    _frieze(cv, rng)
    _carved(cv, rng)
    _simple(cv, rng, "timber", (96, 66, 42), 0.78, stripes=("u", 9))
    _simple(cv, rng, "planks", (128, 92, 60), 0.8, stripes=("v", 6))
    _simple(cv, rng, "bone", (222, 208, 180), 0.62, cells=7, contrast=0.25)
    _simple(cv, rng, "iron", (58, 56, 54), 0.55, metal=0.75)
    _simple(cv, rng, "bronze", (160, 112, 58), 0.45, metal=0.85, contrast=0.4)
    _simple(cv, rng, "hide", (128, 82, 50), 0.85, cells=9, contrast=0.45)
    _simple(cv, rng, "shadow", (36, 30, 26), 0.95, contrast=0.4)
    _simple(cv, rng, "rope", (170, 140, 96), 0.9, stripes=("u", 14))
    _simple(cv, rng, "thatch", (176, 146, 84), 0.92, stripes=("u", 30))
    _simple(cv, rng, "cloth", (190, 150, 84), 0.9, stripes=("v", 5))
    _simple(cv, rng, "soot", (44, 40, 38), 0.7, metal=0.3, contrast=0.5)
    _simple(cv, rng, "sand", (196, 170, 128), 0.95, cells=12, contrast=0.25)
    _banner(cv, rng, "banner_ochre", (184, 128, 46), (122, 40, 28), (60, 38, 26))
    _banner(cv, rng, "banner_madder", (138, 42, 32), (226, 212, 182), (48, 30, 24))
    _banner(cv, rng, "banner_teal", (36, 96, 92), (214, 162, 66), (30, 34, 30))
    _fire(cv, rng)
    _ember(cv, rng)
    return finish(cv)


def finish(cv):
    """(color, normal, orm, glow) arrays from a painted canvas."""
    gy, gx = np.gradient(cv.height * 2.2)
    normal = np.stack((-gx, -gy, np.ones_like(gx)), axis=-1)
    normal = normal / np.linalg.norm(normal, axis=-1, keepdims=True) * 0.5 + 0.5
    orm = np.stack((cv.ao, np.clip(cv.rough, 0.04, 1), cv.metal), axis=-1)
    return np.clip(cv.color, 0, 1), normal, orm, np.clip(cv.glow, 0, 1)


def downsize(array, size):
    """Box-filter a square array to `size` (a power-of-two divisor of its edge)."""
    factor = array.shape[0] // size
    if factor <= 1:
        return array
    return array.reshape(size, factor, size, factor, -1).mean(axis=(1, 3))
