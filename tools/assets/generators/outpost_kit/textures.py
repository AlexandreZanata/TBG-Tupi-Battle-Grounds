"""Procedural PBR trimsheet painter for Explorer Outpost assets (ART-009).

Generates one cohesive semi-realistic frontier atlas (`color` sRGB, tangent
`normal`, and half-resolution packed `orm`) with eight material zones matched
to `builder.REGIONS`:
  timber  - weathered dark tropical hardwood posts, beams, rafters & rails
  planks  - horizontal cabin siding, veranda decking, crate & barrel staves
  thatch  - layered golden-brown dried palm/reed roofing strands & step eaves
  stone   - fitted river-cobble foundation masonry with earth-lime mortar & moss
  leather - tanned saddle-brown hide awning & strapped packs with stitches
  rope    - coarse braided hemp/sisal lashings
  iron    - hammered dark forged hinges, brackets, rings & barrel hoops
  sign    - weathered pale cedar board with carved frontier compass emblem
"""

import numpy as np

from generators.sculpt.bake import linear

from .builder import REGIONS, UV_PAD

NORMAL_STRENGTH = 2.8


def _rgb(params, key):
    return np.array([linear(params[f"{key}_{c}"]) for c in ("r", "g", "b")])


def _noise(rng, h, w, scale):
    """Smooth value noise of shape (h, w) with approximate cell size `scale` px."""
    ch = max(2, h // max(1, scale))
    cw = max(2, w // max(1, scale))
    grid = rng.random((ch + 1, cw + 1))
    ty = np.linspace(0.0, ch, h, endpoint=False)
    tx = np.linspace(0.0, cw, w, endpoint=False)
    iy, ix = ty.astype(int), tx.astype(int)
    fy, fx = ty - iy, tx - ix
    fy = fy * fy * (3.0 - 2.0 * fy)
    fx = fx * fx * (3.0 - 2.0 * fx)
    r0 = grid[iy][:, ix] * (1.0 - fx)[None, :] + grid[iy][:, ix + 1] * fx[None, :]
    r1 = grid[iy + 1][:, ix] * (1.0 - fx)[None, :] + grid[iy + 1][:, ix + 1] * fx[None, :]
    return r0 * (1.0 - fy)[:, None] + r1 * fy[:, None]


def _fbm(rng, h, w, scales):
    acc = np.zeros((h, w))
    weight = 1.0
    total = 0.0
    for sc in scales:
        acc += _noise(rng, h, w, sc) * weight
        total += weight
        weight *= 0.5
    return acc / total


def _slices(name, size):
    u0, v0, u1, v1 = REGIONS[name]
    return slice(int(round(v0 * size)), int(round(v1 * size))), slice(int(round(u0 * size)), int(round(u1 * size)))


def _paint_timber(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("timber", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "timber")
    fine = _noise(rng, h, w, max(2, size // 180))
    macro = _fbm(rng, h, w, [max(4, size // 20), max(3, size // 48)])
    # Fibrous vertical wood grain + dark weather checks along v.
    grain = 0.5 + 0.5 * np.sin(u * (0.26 * 512.0 / size) + macro * 8.0 + 0.65 * fine)
    check = np.clip((np.abs(np.sin(u * (0.12 * 512.0 / size) + macro * 5.0)) - 0.79) / 0.19, 0.0, 1.0)
    check *= check * (3.0 - 2.0 * check)
    # Rich natural Brazilian hardwood brightness + mossy/earthy splash near post footing!
    grad = 0.88 + 0.26 * (v / max(h - 1, 1))
    out = base[None, None, :] * 1.18 * (0.78 + 0.26 * grain[..., None]) * (0.86 + 0.24 * macro[..., None]) * grad[..., None]
    out *= (1.0 - 0.31 * check[..., None])
    # Damp ground-splash darkening + velvety green moss climbing lower 24% of timber posts.
    moss_mask = np.clip((0.24 - v / max(h - 1, 1)) * 4.2, 0.0, 1.0) * np.clip((macro - 0.36) * 2.6, 0.0, 1.0)
    moss_col = np.array([linear(0.22), linear(0.36), linear(0.13)])
    out = out * (1.0 - 0.62 * moss_mask[..., None]) + moss_col[None, None, :] * (0.62 * moss_mask[..., None])

    color[rows, cols] = out
    height[rows, cols] = 0.27 * grain + 0.11 * fine - 0.35 * check
    rough[rows, cols] = np.clip(0.84 - 0.10 * grain + 0.12 * check + 0.06 * moss_mask, 0.64, 0.96)
    metal[rows, cols] = 0.0
    ao[rows, cols] = np.clip(1.0 - 0.26 * check - 0.08 * (1.0 - grain), 0.42, 1.0)


def _paint_planks(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("planks", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "plank")
    plank_count = 6
    plank_h = max(4.0, h / plank_count)
    plank_idx = np.floor(v / plank_h).astype(int)
    local_v = (v % plank_h) / plank_h
    # Staggered vertical plank seams and per-plank value shifts.
    plank_shift = (plank_idx * 173 + 41) % max(1, w)
    plank_tones = np.array([0.84, 1.06, 0.93, 1.12, 0.88, 1.02, 0.95])
    tone = plank_tones[plank_idx % len(plank_tones)]
    macro = _fbm(rng, h, w, [max(4, size // 28), max(2, size // 96)])
    grain = 0.5 + 0.5 * np.sin(v * (0.30 * 512.0 / size) + macro * 5.4)
    # Horizontal plank gap groove + subtle bevel shadow.
    gap_h = np.clip(1.0 - np.minimum(local_v, 1.0 - local_v) / 0.095, 0., 1.)
    bevel_h = np.clip(np.minimum(local_v, 1.0 - local_v) / 0.12, 0.0, 1.0)
    # Staggered end butt-joint seam.
    butt_u = (u + plank_shift) % max(1, w)
    gap_v = np.clip(1.0 - np.minimum(butt_u, w - butt_u) / max(2., w * 0.011), 0., 1.)
    gap = np.maximum(gap_h, gap_v)
    # Small dark forged nail heads near plank butt ends.
    nail_u = np.abs(butt_u - max(4, int(w * 0.045))) < max(1.5, w * 0.008)
    nail_v = (np.abs(local_v - 0.28) < 0.055) | (np.abs(local_v - 0.72) < 0.055)
    nail = nail_u & nail_v & (gap < 0.05)

    # Slightly warmer natural seasoned cedar midtone so shaded cabins stay readable and rich!
    out = base[None, None, :] * 1.22 * tone[..., None] * (0.82 + 0.26 * grain[..., None]) * (0.86 + 0.24 * macro[..., None])
    out *= (0.87 + 0.13 * bevel_h - 0.37 * gap)[..., None]
    out = np.where(nail[..., None], np.array([0.04, 0.038, 0.036])[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = 0.18 * grain + 0.20 * bevel_h + 0.12 * macro - 0.37 * gap
    height[rows, cols] = np.where(nail, 0.55, height[rows, cols])
    rough[rows, cols] = np.where(nail, 0.45, 0.84 - 0.05 * grain + 0.08 * gap)
    metal[rows, cols] = np.where(nail, 0.72, 0.0)
    ao[rows, cols] = 0.79 + 0.19 * bevel_h - 0.17 * gap


def _paint_thatch(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("thatch", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "thatch")
    # Fine parallel reed stalks running vertically along roof pitch (v) with
    # overlapping horizontal bundle tiers for authentic hand-thatched depth.
    coarse = _fbm(rng, h, w, [max(4, size // 24), max(2, size // 64)])
    # Most of the relief belongs to overlapping sheaves. Individual reeds only tint them.
    sheaf = 0.5 + 0.5 * np.sin(u * (0.31 * 512.0 / size) + coarse * 7.6)
    reeds = 0.5 + 0.5 * np.sin((0.83 * u + 0.025 * v) * 512.0 / size + coarse * 9.3)
    stalks = 0.76 * sheaf + 0.24 * reeds
    # Overlapping bundled reed courses (4 horizontal tiers across region).
    tier_h = max(6.0, h / 4.0)
    wavy_v = v + (coarse - 0.5) * tier_h * 0.28
    tier_f = (wavy_v % tier_h) / tier_h
    eave_shadow = np.clip(tier_f / 0.22, 0.0, 1.0)
    # Sun-bleached golden highlights on upper stalks, darker weathered ochre below.
    warm_tip = base * np.array([1.14, 1.09, 0.95])
    deep_shadow = base * np.array([0.60, 0.55, 0.46])
    out = (
        deep_shadow[None, None, :] * (1.0 - stalks[..., None])
        + warm_tip[None, None, :] * stalks[..., None]
    )
    out *= (0.58 + 0.42 * eave_shadow[..., None]) * (0.85 + 0.26 * coarse[..., None])

    color[rows, cols] = out
    height[rows, cols] = 0.23 * stalks + 0.37 * eave_shadow + 0.17 * coarse
    rough[rows, cols] = np.clip(0.92 - 0.08 * stalks, 0.78, 0.97)
    metal[rows, cols] = 0.0
    ao[rows, cols] = np.clip(0.48 + 0.52 * eave_shadow * (0.72 + 0.28 * stalks), 0.38, 1.0)


def _paint_stone(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("stone", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "stone")
    mortar_col = base * np.array([0.52, 0.50, 0.45])
    # Staggered fitted river-stone ashlar courses with irregular wavy mortar joints.
    coarse = _fbm(rng, h, w, [max(4, size // 26), max(2, size // 80)])
    speck = _noise(rng, h, w, max(2, size // 220))
    course_h = max(6.0, h / 4.0)
    wv = v + (coarse - 0.5) * course_h * 0.24
    c_idx = np.floor(wv / course_h).astype(int)
    block_w = max(8.0, w / 3.0)
    wu = u + (c_idx % 2) * (block_w * 0.5) + (coarse - 0.5) * block_w * 0.18
    b_idx = np.floor(wu / block_w).astype(int)
    fv = (wv % course_h) / course_h
    fu = (wu % block_w) / block_w
    edge_dist = np.minimum(np.minimum(fv, 1.0 - fv) * 1.1, np.minimum(fu, 1.0 - fu))
    mortar = edge_dist < 0.095
    stone_dome = np.clip((edge_dist - 0.095) / 0.18, 0.0, 1.0)
    # Per-stone natural color variation (warm sandstone to cool river slate).
    stone_hash = ((c_idx * 31 + b_idx * 17) % 5)
    tints = np.array([
        [0.92, 0.90, 0.86],
        [1.08, 1.02, 0.94],
        [0.86, 0.88, 0.90],
        [1.04, 0.96, 0.88],
        [0.96, 0.98, 0.92],
    ])
    tint = tints[stone_hash]
    out = base[None, None, :] * tint * (0.80 + 0.30 * coarse[..., None]) * (0.92 + 0.16 * speck[..., None])
    # Subtle earthy moss nestled inside mortar crevices.
    moss = mortar & (coarse > 0.56)
    moss_col = np.array([linear(0.24), linear(0.35), linear(0.15)])
    out = np.where(mortar[..., None], mortar_col[None, None, :] * (0.8 + 0.3 * speck[..., None]), out)
    out = np.where(moss[..., None], moss_col[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = np.where(mortar, -0.55 + 0.15 * speck, 0.48 * stone_dome + 0.25 * coarse + 0.12 * speck)
    rough[rows, cols] = np.where(mortar, 0.94, np.clip(0.84 - 0.12 * speck + 0.08 * coarse, 0.68, 0.95))
    metal[rows, cols] = 0.0
    ao[rows, cols] = np.where(mortar, 0.42, 0.72 + 0.28 * stone_dome)


def _paint_leather(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("leather", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "leather")
    mottle = _fbm(rng, h, w, [max(4, size // 28), max(2, size // 96)])
    pebble = _noise(rng, h, w, max(2, size // 180))
    # Border rawhide whip-stitching along left/right edges of tanned hides.
    edge_u = np.minimum(u, w - 1 - u)
    edge_v = np.minimum(v, h - 1 - v)
    edge = np.minimum(edge_u, edge_v)
    stitch_band = (edge > max(2, int(w * 0.045))) & (edge < max(4, int(w * 0.085)))
    stitch_dash = ((u + v) // max(3, int(size * 0.012))) % 2 == 0
    stitch = stitch_band & stitch_dash
    seam_crease = np.abs(edge - max(5, int(w * 0.11))) < 1.5

    out = base[None, None, :] * (0.76 + 0.38 * mottle[..., None]) * (0.93 + 0.14 * pebble[..., None])
    out = np.where(seam_crease[..., None], out * 0.48, out)
    out = np.where(stitch[..., None], np.array([linear(0.74), linear(0.60), linear(0.38)])[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = 0.22 * pebble + 0.16 * mottle - 0.35 * seam_crease + 0.35 * stitch
    rough[rows, cols] = np.clip(0.62 - 0.12 * mottle + 0.18 * stitch, 0.44, 0.85)
    metal[rows, cols] = 0.0
    ao[rows, cols] = np.where(seam_crease, 0.55, 0.88 + 0.12 * mottle)


def _paint_rope(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("rope", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "rope")
    fine = _noise(rng, h, w, max(2, size // 180))
    # Bold braided hemp diagonal strand twists.
    twist = 0.5 + 0.5 * np.sin((u * 0.55 + v * 0.85) * (512.0 / size))
    sub = 0.5 + 0.5 * np.sin((u * 1.4 - v * 0.6) * (512.0 / size))
    out = base[None, None, :] * (0.64 + 0.46 * twist[..., None]) * (0.90 + 0.16 * fine[..., None])

    color[rows, cols] = out
    height[rows, cols] = 0.55 * twist + 0.20 * sub + 0.12 * fine
    rough[rows, cols] = 0.91
    metal[rows, cols] = 0.0
    ao[rows, cols] = 0.62 + 0.38 * twist


def _paint_iron(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("iron", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    base = _rgb(params, "iron")
    hammer = _fbm(rng, h, w, [max(3, size // 42), max(2, size // 128)])
    wear = np.clip((hammer - 0.56) * 2.4, 0.0, 1.0)
    out = base[None, None, :] * (0.74 + 0.48 * hammer[..., None]) + wear[..., None] * 0.05

    color[rows, cols] = np.clip(out, 0.0, 1.0)
    height[rows, cols] = 0.35 * hammer
    rough[rows, cols] = np.clip(0.50 - 0.18 * wear, 0.26, 0.66)
    metal[rows, cols] = 0.82
    ao[rows, cols] = 0.82 + 0.18 * hammer


def _paint_sign(params, rng, size, color, height, rough, metal, ao):
    rows, cols = _slices("sign", size)
    h, w = rows.stop - rows.start, cols.stop - cols.start
    v, u = np.mgrid[0:h, 0:w]
    base = _rgb(params, "plank") * np.array([1.26, 1.18, 1.04])
    carve_dark = _rgb(params, "timber") * 0.38
    macro = _fbm(rng, h, w, [max(4, size // 36), max(2, size // 110)])
    grain = 0.5 + 0.5 * np.sin((v * (0.45 * 512.0 / size) + macro * 5.0))
    # Normalized board coordinates [-1, 1].
    nx = (u / max(w - 1, 1)) * 2.0 - 1.0
    ny = (v / max(h - 1, 1)) * 2.0 - 1.0
    # Carved rectangular border frame.
    border = ((np.abs(nx) > 0.78) & (np.abs(nx) < 0.88) & (np.abs(ny) < 0.88)) | (
        (np.abs(ny) > 0.78) & (np.abs(ny) < 0.88) & (np.abs(nx) < 0.88)
    )
    # Carved Explorer Outpost compass star emblem in center of signboard.
    r = np.hypot(nx * 1.15, ny * 1.15)
    ring = (r > 0.44) & (r < 0.54)
    star_h = (np.abs(ny) < 0.14 * np.clip(1.0 - np.abs(nx) / 0.52, 0.0, 1.0)) & (np.abs(nx) < 0.52)
    star_v = (np.abs(nx) < 0.14 * np.clip(1.0 - np.abs(ny) / 0.52, 0.0, 1.0)) & (np.abs(ny) < 0.52)
    carved = border | ring | star_h | star_v

    out = base[None, None, :] * (0.82 + 0.24 * grain[..., None]) * (0.90 + 0.16 * macro[..., None])
    out = np.where(carved[..., None], carve_dark[None, None, :], out)

    color[rows, cols] = out
    height[rows, cols] = np.where(carved, -0.45, 0.20 * grain + 0.12 * macro)
    rough[rows, cols] = np.where(carved, 0.90, 0.74)
    metal[rows, cols] = 0.0
    ao[rows, cols] = np.where(carved, 0.55, 0.92)


def _normal(height, strength):
    dy, dx = np.gradient(height)
    dy *= 2.0 * strength
    dx *= 2.0 * strength
    normal = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal * 0.5 + 0.5


def paint(params, seed, size=512, weathered=False):
    """Return (color, normal, orm) as RGBA float arrays (rows bottom-up)."""
    rng = np.random.default_rng(seed)
    color = np.zeros((size, size, 3))
    height = np.zeros((size, size))
    rough = np.full((size, size), 0.8)
    metal = np.zeros((size, size))
    ao = np.ones((size, size))

    _paint_timber(params, rng, size, color, height, rough, metal, ao)
    _paint_planks(params, rng, size, color, height, rough, metal, ao)
    _paint_thatch(params, rng, size, color, height, rough, metal, ao)
    _paint_stone(params, rng, size, color, height, rough, metal, ao)
    _paint_leather(params, rng, size, color, height, rough, metal, ao)
    _paint_rope(params, rng, size, color, height, rough, metal, ao)
    _paint_iron(params, rng, size, color, height, rough, metal, ao)
    _paint_sign(params, rng, size, color, height, rough, metal, ao)

    if weathered:
        from . import weathering
        weathering.apply(color, height, rough, ao, size, seed)

    def rgba(rgb):
        return np.concatenate((np.clip(rgb, 0.0, 1.0), np.ones((*rgb.shape[:2], 1))), axis=-1)

    half = size // 2
    height_half = height.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm = np.ones((half, half, 3))
    orm[..., 0] = ao.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 1] = rough.reshape(half, 2, half, 2).mean(axis=(1, 3))
    orm[..., 2] = metal.reshape(half, 2, half, 2).mean(axis=(1, 3))
    normal = np.empty((half, half, 3))
    strengths = {"timber": 1.15, "planks": 1.35, "thatch": 1.30}
    for name in REGIONS:
        rows, cols = _slices(name, half)
        normal[rows, cols] = _normal(height_half[rows, cols], strengths.get(name, NORMAL_STRENGTH)
                                     * max(1.0, half / 384.0))
        # Extend this trim's last sampled texels into its gutter, including tangent vectors.
        for image in (color, normal, orm):
            edge = image.shape[0]
            rows, cols = _slices(name, edge)
            patch = image[rows, cols]
            gutter = max(1, round(UV_PAD * edge))
            patch[:gutter] = patch[gutter]
            patch[-gutter:] = patch[-gutter-1]
            patch[:, :gutter] = patch[:, gutter:gutter+1]
            patch[:, -gutter:] = patch[:, -gutter-1:-gutter]
    return rgba(color), rgba(normal), rgba(orm)
