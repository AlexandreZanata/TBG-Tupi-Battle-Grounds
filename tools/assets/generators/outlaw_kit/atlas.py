"""One shared, tileable PBR trim atlas for every outlaw kit piece and all three organizations.

Painted with NumPy from a fixed kit seed (reusing the arena painters), rows bottom-up.
Organization colours live in their own canvas and banner regions, so a variant is a
remap of regions, never a new texture.
"""

from math import tau

import numpy as np

from generators.ancestral_arena.atlas import (Canvas, _ember, _fbm, _fire, _linear, _masonry, _pnoise, _simple,
                                              finish)

KIT_SEED = 7140
SIZE = 1024
REGIONS = {
    "timber": (0.0, 0.75, 0.25, 1.0),
    "planks": (0.25, 0.75, 0.5, 1.0),
    "rubble": (0.5, 0.75, 0.75, 1.0),
    "frost_stone": (0.75, 0.75, 1.0, 1.0),
    "daub": (0.0, 0.5, 0.25, 0.75),
    "thatch": (0.25, 0.5, 0.375, 0.75),
    "canvas_ashclaw": (0.375, 0.5, 0.5, 0.75),
    "canvas_ironfang": (0.5, 0.5, 0.625, 0.75),
    "canvas_frostcrown": (0.625, 0.5, 0.75, 0.75),
    "rust": (0.75, 0.5, 1.0, 0.75),
    "banner_ashclaw": (0.0, 0.25, 0.125, 0.5),
    "banner_ironfang": (0.125, 0.25, 0.25, 0.5),
    "banner_frostcrown": (0.25, 0.25, 0.375, 0.5),
    "hide": (0.375, 0.25, 0.5, 0.5),
    "iron": (0.5, 0.25, 0.625, 0.5),
    "bone": (0.625, 0.25, 0.75, 0.5),
    "ice": (0.75, 0.25, 0.875, 0.5),
    "rope": (0.875, 0.25, 1.0, 0.5),
    "shadow": (0.0, 0.0, 0.125, 0.25),
    "fire": (0.125, 0.0, 0.25, 0.25),
    "ember": (0.25, 0.0, 0.375, 0.25),
    "soot": (0.375, 0.0, 0.5, 0.25),
    "dirt": (0.5, 0.0, 0.75, 0.25),
    "charred": (0.75, 0.0, 1.0, 0.25),
}
TILE_M = {"timber": 2.0, "planks": 2.0, "rubble": 3.0, "frost_stone": 3.0, "daub": 2.0, "thatch": 2.0,
          "canvas_ashclaw": 2.0, "canvas_ironfang": 2.0, "canvas_frostcrown": 2.0, "rust": 2.0, "hide": 2.0,
          "iron": 1.0, "dirt": 3.0, "charred": 2.0, "shadow": 2.0, "soot": 1.0, "ice": 1.0}
GLOWING = ("fire", "ember")
ORG_COLORS = {
    "ashclaw": {"field": (40, 38, 37), "trim": (118, 114, 108), "mark": (232, 112, 38)},
    "ironfang": {"field": (100, 26, 22), "trim": (124, 66, 40), "mark": (168, 166, 160)},
    "frostcrown": {"field": (20, 22, 27), "trim": (230, 236, 242), "mark": (164, 204, 230)},
}


def _uv(cv, name):
    h, w = cv.shape(name)
    v, u = np.mgrid[0:h, 0:w] / np.array([h, w])[:, None, None]
    return h, w, u, v


def _claws(cu, cv_, spread=0.1, bend=0.6, width=0.035, height=0.22):
    out = np.zeros_like(cu, dtype=bool)
    for k in (-1, 0, 1):
        out |= (np.abs(cu - spread * k - bend * (cv_ + 0.05) ** 2) < width) & (np.abs(cv_) < height)
    return out


def _emblem(org, u, v, aspect):
    """Boolean mask of an organization's emblem centred at (0.5, 0.6) of a banner region."""
    cu, cv_ = u - 0.5, (v - 0.6) * aspect
    if org == "ashclaw":
        # Three ember claw slashes raking down-right across an ash disc.
        r = np.sqrt(cu ** 2 + cv_ ** 2)
        disc = np.abs(r - 0.3) < 0.03
        return disc, _claws(cu + 0.2 * cv_, cv_, 0.11, 0.9, 0.04, 0.26)
    if org == "ironfang":
        # A great iron fang (curved triangle) flanked by two small ones, rivets along the band.
        def fang(x0, width, depth):
            t = (0.18 - cv_) / depth  # 0 at the root band, 1 at the tip
            half = width * (1 - t) * (1 - 0.25 * t)
            return (t >= 0) & (t <= 1) & (np.abs(cu - x0 - 0.05 * t * t) < half)
        band = (np.abs(cv_ - 0.22) < 0.04) & (np.abs(cu) < 0.36)
        rivets = band & (np.abs(((cu + 0.36) / 0.09) % 1.0 - 0.5) < 0.18) & (np.abs(cv_ - 0.22) < 0.018)
        return band & ~rivets, fang(0.0, 0.13, 0.62) | fang(-0.24, 0.06, 0.3) | fang(0.24, 0.06, 0.3)
    # frostcrown: a band with five ice spikes, the centre one tallest.
    band = (cv_ > -0.18) & (cv_ < -0.08) & (np.abs(cu) < 0.34)
    spikes = np.zeros_like(cu, dtype=bool)
    for k, height in zip((-2, -1, 0, 1, 2), (0.26, 0.36, 0.5, 0.36, 0.26)):
        x0 = k * 0.15
        t = (cv_ + 0.08) / height
        spikes |= (t >= 0) & (t <= 1) & (np.abs(cu - x0) < 0.055 * (1 - t))
    return band, spikes


def _org_banner(cv, rng, org):
    name = f"banner_{org}"
    colors = ORG_COLORS[org]
    h, w, u, v = _uv(cv, name)
    weave = 0.05 * np.cos(tau * u * 60) + 0.05 * np.cos(tau * v * 120)
    grain = _fbm(rng, h, w, 6)
    border = (u < 0.08) | (u > 0.92) | (v > 0.94)
    stripe = (v > 0.2) & (v < 0.24)
    base, mark = _emblem(org, u, v, h / w * 0.5)
    color = np.ones((h, w, 3)) * _linear(colors["field"])
    color = np.where((border | stripe | base)[..., None], _linear(colors["trim"]), color)
    color = np.where(mark[..., None], _linear(colors["mark"]), color)
    # Ragged hem: torn notches at the bottom read as raider cloth.
    torn = v < 0.12 * (0.4 + 0.6 * _pnoise(rng, h, w, 2, 9))
    color = np.where(torn[..., None], _linear(colors["field"]) * 0.45, color)
    color *= (0.82 + 0.22 * grain + weave)[..., None]
    if org == "ashclaw":
        color *= (1 - 0.3 * np.clip(_fbm(rng, h, w, 3) - 0.5, 0, 1) * 2)[..., None]  # soot staining
    cv.put(name, color, weave * 2 + 0.2 * grain + 0.3 * mark, 0.9, 0.0, 0.92 + 0.08 * grain)


def _canvas(cv, rng, org):
    """Tent cloth: weathered weave in the org field colour with trim bands and a repeated mark."""
    name = f"canvas_{org}"
    colors = ORG_COLORS[org]
    h, w, u, v = _uv(cv, name)
    grain = _fbm(rng, h, w, 5)
    weave = 0.04 * np.cos(tau * u * 80) + 0.04 * np.cos(tau * v * 80)
    field = {"ashclaw": (98, 94, 88), "ironfang": (122, 60, 40), "frostcrown": (196, 210, 222)}[org]
    color = np.ones((h, w, 3)) * _linear(field)
    bands = (np.abs(v - 0.15) < 0.04) | (np.abs(v - 0.85) < 0.04)
    trim = colors["trim"] if org != "frostcrown" else colors["field"]
    color = np.where(bands[..., None], _linear(trim), color)
    if org == "ashclaw":
        marks = _claws((u % 0.5) * 2 - 0.5, v - 0.5, 0.1, 0.7, 0.03, 0.18)
        color = np.where(marks[..., None], _linear(colors["mark"]), color)
    elif org == "ironfang":
        patches = _pnoise(rng, h, w, 4, 4) > 0.68
        color = np.where(patches[..., None], color * 0.7 + _linear((80, 52, 36)) * 0.3, color)
    else:
        zig = np.abs(v - 0.5 - 0.06 * np.abs(((u * 8) % 1.0) - 0.5)) < 0.025
        color = np.where(zig[..., None], _linear(colors["mark"]), color)
    stain = np.clip((_fbm(rng, h, w, 3) - 0.45) * 2.0, 0, 1) * (1 - v) * 0.5
    color *= (0.86 + 0.2 * grain + weave - stain)[..., None]
    cv.put(name, color, weave * 3 + 0.3 * grain, 0.92, 0.0, 0.9 + 0.1 * grain)


def _rust(cv, rng):
    """Riveted plates of rusted iron with streaks and chipped dark-red paint."""
    h, w, u, v = _uv(cv, "rust")
    grain = _fbm(rng, h, w, 7)
    pu, pv = (u * 2) % 1.0, (v * 2) % 1.0
    seam = (np.minimum(pu, 1 - pu) < 0.02) | (np.minimum(pv, 1 - pv) < 0.02)
    rivet = (np.minimum(pv, 1 - pv) < 0.07) & (np.abs(((pu * 6) % 1.0) - 0.5) < 0.12) & \
        (np.abs(np.minimum(pv, 1 - pv) - 0.045) < 0.02)
    streak = _pnoise(rng, h, w, 2, 16) * (1 - pv)
    paint = _pnoise(rng, h, w, 6, 6) > 0.6
    color = _linear((112, 62, 38)) * (0.75 + 0.45 * grain)[..., None]
    color = np.where(paint[..., None], _linear((92, 26, 22)) * (0.8 + 0.3 * grain)[..., None], color)
    color *= (1 - 0.35 * streak)[..., None]
    color = np.where(seam[..., None], color * 0.45, color)
    color = np.where(rivet[..., None], _linear((70, 64, 60)), color)
    height = 0.5 * grain - 0.6 * seam + 0.7 * rivet
    cv.put("rust", color, height, np.where(paint, 0.7, 0.85), np.where(paint, 0.1, 0.45), np.where(seam, 0.6, 1.0))


def _ice(cv, rng):
    h, w, u, v = _uv(cv, "ice")
    grain = _fbm(rng, h, w, 6)
    cracks = np.abs(_pnoise(rng, h, w, 8, 8) - 0.5) < 0.03
    color = _linear((176, 214, 236)) * (0.85 + 0.3 * grain)[..., None]
    color = np.where(cracks[..., None], _linear((236, 246, 252)), color)
    cv.put("ice", color, 0.3 * grain + 0.3 * cracks, 0.25, 0.0, 1.0)


def paint():
    """Every region of the outlaw atlas: (color, normal, orm, glow) float arrays, rows bottom-up."""
    rng = np.random.default_rng(KIT_SEED)
    cv = Canvas(SIZE, REGIONS)
    _simple(cv, rng, "timber", (88, 64, 44), 0.82, stripes=("u", 7), contrast=0.4)
    _simple(cv, rng, "planks", (112, 96, 78), 0.85, stripes=("v", 6), contrast=0.4)
    _masonry(cv, rng, "rubble", (138, 126, 110), (0.6, 0.35, 0.5, 0.4, 0.55), (0.12, 0.3), tone=0.16,
             joint_px=3.0, chip=1.4, streaks=0.3)
    _masonry(cv, rng, "frost_stone", (150, 162, 172), (0.5, 0.5, 0.5, 0.5), (0.2, 0.36), tone=0.07,
             joint_px=2.5, chip=0.4, streaks=0.2)
    _simple(cv, rng, "daub", (150, 124, 92), 0.95, cells=8, contrast=0.45)
    _simple(cv, rng, "thatch", (150, 128, 78), 0.92, stripes=("u", 30))
    for org in ORG_COLORS:
        _canvas(cv, rng, org)
        _org_banner(cv, rng, org)
    _rust(cv, rng)
    _simple(cv, rng, "hide", (126, 92, 62), 0.85, cells=9, contrast=0.45)
    _simple(cv, rng, "iron", (66, 64, 62), 0.5, metal=0.8, contrast=0.35)
    _simple(cv, rng, "bone", (214, 200, 172), 0.62, cells=7, contrast=0.25)
    _ice(cv, rng)
    _simple(cv, rng, "rope", (160, 132, 90), 0.9, stripes=("u", 14))
    _simple(cv, rng, "shadow", (30, 26, 24), 0.95, contrast=0.4)
    _fire(cv, rng)
    _ember(cv, rng)
    _simple(cv, rng, "soot", (40, 38, 36), 0.75, metal=0.2, contrast=0.5)
    _simple(cv, rng, "dirt", (118, 98, 74), 0.95, cells=12, contrast=0.35)
    _simple(cv, rng, "charred", (46, 38, 32), 0.9, stripes=("u", 9), contrast=0.6)
    return finish(cv)
