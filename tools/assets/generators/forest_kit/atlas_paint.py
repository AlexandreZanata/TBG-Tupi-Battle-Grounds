"""Procedural vegetation texture atlases: tileable bark sheets and veined leaf/twig cutout sheets.

Bark sheet (OPAQUE, square): `MOSS` and `CLEAN` share one bark pattern that tiles in both
directions (moss, lichen and soil stain fade out toward the top of `MOSS`, so the lower trunk
can switch to `CLEAN` seamlessly), plus an end-grain disc and a weathered dead-wood strip.
Foliage sheet (MASK, square): a tileable twig-bark strip along the bottom (secondary branches
and twigs fade with the leaves) and per-species leaf sprays painted leaf by leaf with veins,
pigment variation, rims, young and ageing leaves, insect holes and contact occlusion.
Arrays are bottom-up (`v = 0` is the first row), color in sRGB, ready for `build_blender_maps`.
"""

from math import cos, pi, sin, tau

import numpy as np

from . import botanical_atlas as ba

BARK_TOP = 0.8125
MOSS = (0.002, 0.002, 0.498, BARK_TOP - 0.002)
CLEAN = (0.502, 0.002, 0.998, BARK_TOP - 0.002)
DEAD = (0.1895, BARK_TOP + 0.002, 0.998, 0.998)
END_GRAIN = (0.09375, 0.90625, 0.082)
TWIG_TOP = 0.0625
TWIG = (0.002, 0.003, 0.998, TWIG_TOP - 0.003)


def region_box(region, inset=0.0):
    u0, v0, u1, v1 = region
    return (u0 + inset, v0 + inset, u1 - inset, v1 - inset)


# ----------------------------------------------------------------------------- noise helpers

def pnoise(rng, w, h, cx, cy):
    """Value noise on a w x h canvas that tiles with periods w and h (cx, cy cells)."""
    grid = rng.random((cy, cx))
    x = np.arange(w) * (cx / w)
    y = np.arange(h) * (cy / h)
    xi, yi = x.astype(int), y.astype(int)
    fx, fy = x - xi, y - yi
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    x0, x1, y0, y1 = xi % cx, (xi + 1) % cx, yi % cy, (yi + 1) % cy
    a = grid[y0][:, x0] * (1 - fx) + grid[y0][:, x1] * fx
    b = grid[y1][:, x0] * (1 - fx) + grid[y1][:, x1] * fx
    return a * (1 - fy)[:, None] + b * fy[:, None]


def pfbm(rng, w, h, cx, cy, octaves=4):
    acc, weight, total = np.zeros((h, w)), 1.0, 0.0
    for o in range(octaves):
        acc += pnoise(rng, w, h, cx << o, cy << o) * weight
        total += weight
        weight *= 0.5
    return acc / total


def pworley(rng, w, h, nx, ny, warp_x=None, warp_y=None):
    """Tileable cellular noise: nearest (F1) and second (F2) feature distances and cell hash."""
    jitter = rng.random((ny, nx, 2)) * 0.8 + 0.1
    tint = rng.random((ny, nx))
    y, x = np.mgrid[0:h, 0:w]
    gx = x * (nx / w) + (0 if warp_x is None else warp_x)
    gy = y * (ny / h) + (0 if warp_y is None else warp_y)
    cx, cy = np.floor(gx).astype(int), np.floor(gy).astype(int)
    f1 = np.full((h, w), 9.0)
    f2 = np.full((h, w), 9.0)
    ids = np.zeros((h, w))
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            nxi, nyi = (cx + dx) % nx, (cy + dy) % ny
            px = cx + dx + jitter[nyi, nxi, 0]
            py = cy + dy + jitter[nyi, nxi, 1]
            d = np.hypot(gx - px, gy - py)
            closer = d < f1
            f2 = np.where(closer, f1, np.minimum(f2, d))
            ids = np.where(closer, tint[nyi, nxi], ids)
            f1 = np.where(closer, d, f1)
    return f1, f2, ids


def periodic_normal(height, strength):
    dx = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * strength
    dy = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * strength
    n = np.stack((-dx, -dy, np.ones_like(height)), axis=-1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5


def to_srgb(lin):
    lin = np.clip(lin, 0.0, 1.0)
    return np.where(lin <= 0.0031308, lin * 12.92, 1.055 * np.power(lin, 1 / 2.4) - 0.055)


def lin(rgb):
    return np.asarray(ba._srgb_to_linear(rgb), dtype=np.float64)


def box_blur(a, r):
    """Separable box blur with edge clamping (r in pixels)."""
    if r < 1:
        return a
    out = a
    for axis in (0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (r + 1, r)
        p = np.pad(out, pad, mode="edge")
        c = np.cumsum(p, axis=axis)
        hi = np.take(c, np.arange(2 * r + 1, c.shape[axis]), axis=axis)
        lo = np.take(c, np.arange(0, c.shape[axis] - 2 * r - 1), axis=axis)
        out = (hi - lo) / (2 * r + 1)
    return out


def _orm(ao, rough):
    h, w = ao.shape
    orm = np.ones((h // 2, w // 2, 4))
    orm[..., 0] = ao.reshape(h // 2, 2, w // 2, 2).mean(axis=(1, 3))
    # ENV07 vegetation range: roughness 0.55-0.80 everywhere, metallic 0.
    orm[..., 1] = np.clip(rough.reshape(h // 2, 2, w // 2, 2).mean(axis=(1, 3)), 0.55, 0.80)
    orm[..., 2] = 0.0
    return orm


# ----------------------------------------------------------------------------- bark sheet

def _bark_pattern(style, rng, w, h):
    """Tileable bark relief and tone (both 0..1) on a w x h tile."""
    y, x = np.mgrid[0:h, 0:w]
    xf, yf = x / w, y / h
    warp = (pfbm(rng, w, h, 3, 4) - 0.5) * 0.30 + (pfbm(rng, w, h, 12, 16) - 0.5) * 0.06
    fine = pfbm(rng, w, h, 24, 36, 3)
    if style == "furrowed":
        # Long narrow vertical plates split by wide, deep anastomosing furrows; fibrous plate faces.
        f1, f2, ids = pworley(rng, w, h, 12, 4, warp_x=warp * 1.6, warp_y=warp * 0.5)
        edge = f2 - f1 + (fine - 0.5) * 0.22
        furrow = 1.0 - np.clip(edge / 0.34, 0.0, 1.0) ** 0.85
        fibre = 0.5 + 0.5 * np.cos(tau * (xf * 110 + warp * 18 + fine * 1.2))
        fibre2 = pfbm(rng, w, h, 128, 6, 2)
        crack = np.clip((0.5 + 0.5 * np.cos(tau * (yf * 9 + warp * 5 + ids * 4)) - 0.95) * 14, 0, 1) * (furrow < 0.3)
        relief = np.clip(0.25 + 0.55 * (1 - furrow) + 0.10 * fibre + 0.10 * (fibre2 - 0.5) - 0.25 * crack, 0, 1)
        tone = np.clip(0.62 + 0.32 * (ids - 0.5) + 0.10 * fibre + 0.30 * (fibre2 - 0.5)
                       - 0.80 * furrow ** 1.3 - 0.35 * crack, 0.06, 1.2)
    elif style == "ringed":
        ring_phase = (yf * 6 + warp * 0.25) % 1.0
        ring = np.exp(-((ring_phase - 0.5) / 0.035) ** 2)
        lent = np.clip((pfbm(rng, w, h, 40, 160, 2) - 0.70) * 8.0, 0, 1)
        relief = np.clip(0.5 + 0.18 * (fine - 0.5) + 0.30 * ring - 0.12 * lent, 0, 1)
        tone = np.clip(0.80 + 0.30 * (fine - 0.5) - 0.28 * ring - 0.25 * lent + 0.08 * (warp * 3), 0, 1.2)
    elif style == "plated":
        # Araucaria: rough flaking scales, red-brown inner bark exposed between them.
        f1, f2, ids = pworley(rng, w, h, 6, 11, warp_x=warp * 1.5, warp_y=warp * 1.5)
        edge = f2 - f1
        gap = 1.0 - np.clip(edge / 0.12, 0.0, 1.0)
        flake = pfbm(rng, w, h, 30, 40, 3)
        lip = np.clip(1.0 - f1 * 1.1, 0, 1)
        relief = np.clip(0.35 + 0.40 * lip + 0.22 * (flake - 0.5) - 0.55 * gap, 0, 1)
        tone = np.clip(0.62 + 0.30 * (ids - 0.5) + 0.30 * (flake - 0.5) + 0.12 * lip, 0, 1.0)
        tone = np.where(gap > 0.55, 1.15, tone)  # inner bark shows red-brown in the cracks
    elif style == "fibrous":
        a = xf * 4 + yf * 5 + warp * 0.8
        b = xf * 4 - yf * 5 + warp * 0.8
        da = np.abs((a % 1.0) - 0.5) * 2
        db = np.abs((b % 1.0) - 0.5) * 2
        cell = np.maximum(da, db)
        scar = np.clip((0.42 - (1 - da) * (1 - db) ** 0.5) * 3.0, 0, 1)
        scar_core = np.clip(((1 - da) * (1 - db) - 0.55) * 5.0, 0, 1)
        fibre = 0.5 + 0.5 * np.cos(tau * (xf * 70 + warp * 14))
        relief = np.clip(0.45 + 0.35 * (1 - cell) - 0.35 * scar_core + 0.12 * fibre + 0.1 * (fine - 0.5), 0, 1)
        tone = np.clip(0.55 + 0.35 * (1 - cell) + 0.25 * fibre - 0.45 * scar_core + 0.15 * (fine - .5) - 0.1 * scar, 0, 1.2)
    else:  # smooth stems
        lent = np.clip((pfbm(rng, w, h, 40, 120, 2) - 0.72) * 8.0, 0, 1)
        streak = 0.5 + 0.5 * np.cos(tau * (xf * 9 + warp * 2.0))
        relief = np.clip(0.5 + 0.2 * (fine - 0.5) + 0.1 * streak - 0.15 * lent, 0, 1)
        tone = np.clip(0.75 + 0.25 * (fine - 0.5) + 0.12 * streak - 0.2 * lent, 0, 1.2)
    return relief, tone, fine, warp


def _bark_tile(style, rng, w, h, bark, moss_amount, lichen_amount, mossy):
    relief, tone, fine, warp = _bark_pattern(style, np.random.default_rng(rng.integers(1 << 30)), w, h)
    v = (np.arange(h) / h)[:, None] * np.ones((1, w))
    col = bark[None, None, :] * (0.55 + 0.75 * tone[..., None])
    weather = np.clip(relief - 0.55, 0, 1)[..., None] * 0.35
    col = col * (1 - weather) + np.array([0.20, 0.19, 0.17]) * weather
    if style == "plated":
        inner = np.clip((tone - 1.0) * 6.0, 0, 1)[..., None]
        col = col * (1 - inner) + bark[None, None, :] * np.array([1.9, 1.15, 0.8]) * inner
    rough = np.clip(0.80 + 0.12 * (1 - relief) - 0.05 * fine, 0.72, 0.96)
    lichen_rng = np.random.default_rng(rng.integers(1 << 30))
    lichen = np.clip((pfbm(lichen_rng, w, h, 5, 7) - 0.58) * 5.0, 0, 1)
    speckle = np.clip((pfbm(lichen_rng, w, h, 96, 150, 2) - 0.45) * 5.0, 0, 1)
    lichen *= speckle * np.clip((relief - 0.35) * 3.0, 0, 1) * lichen_amount
    lichen_col = np.array([0.30, 0.33, 0.26]) * (0.8 + 0.4 * fine[..., None])
    col = col * (1 - lichen[..., None]) + lichen_col * lichen[..., None]
    relief = relief + 0.05 * lichen
    if mossy:
        grow = np.clip(1.0 - v / 0.92, 0, 1) ** 1.4
        patches = np.clip((pfbm(np.random.default_rng(rng.integers(1 << 30)), w, h, 4, 6) - 0.30) * 2.4, 0, 1)
        crev = np.clip(1.0 - relief * 1.3, 0, 1)
        moss = np.clip(patches * grow * (0.45 + 0.9 * crev) * moss_amount * 1.6, 0, 0.92)
        clump = pfbm(np.random.default_rng(rng.integers(1 << 30)), w, h, 48, 64, 2)
        moss_col = np.array([0.050, 0.095, 0.022]) * (0.7 + 0.7 * clump[..., None])
        moss_col = moss_col * (1 - 0.35 * grow[..., None]) + np.array([0.06, 0.07, 0.025]) * 0.35 * grow[..., None]
        col = col * (1 - moss[..., None]) + moss_col * moss[..., None]
        relief = relief + 0.22 * moss * clump
        rough = np.clip(rough + 0.08 * moss, 0.72, 0.97)
        soil = np.clip((0.16 - v) / 0.16, 0, 1) ** 1.5 * 0.65
        col = col * (1 - soil[..., None]) + np.array([0.045, 0.034, 0.022]) * soil[..., None]
    ao = np.clip(0.55 + 0.45 * relief, 0.45, 1.0)
    return col, relief, rough, ao


def _end_grain(rng, n, bark):
    y, x = np.mgrid[0:n, 0:n]
    cx = cy = (n - 1) / 2
    # The square is (1 - BARK_TOP) of the sheet wide; the disc radius is END_GRAIN[2] of the sheet.
    r = np.hypot(x - cx, y - cy) / (n * END_GRAIN[2] / (1.0 - BARK_TOP))
    ang = np.arctan2(y - cy, x - cx)
    noise = pfbm(rng, n, n, 6, 6, 3)
    rings = 0.5 + 0.5 * np.cos(tau * (r * 9 + noise * 0.8))
    crack = np.clip((np.abs(np.sin(ang * 3 + noise * 4)) - 0.97) * 30, 0, 1) * (r > 0.2)
    wood = np.array([0.36, 0.25, 0.14]) * (0.75 + 0.35 * rings[..., None]) * (1 - 0.6 * crack[..., None])
    rim = np.clip((r - 0.86) * 12, 0, 1)[..., None]
    col = wood * (1 - rim) + bark * 0.6 * rim
    relief = np.clip(0.5 + 0.2 * rings - 0.4 * crack - 0.2 * rim[..., 0], 0, 1)
    return col, relief, np.full((n, n), 0.88), np.clip(0.7 + 0.3 * relief, 0, 1)


def _dead_wood(rng, w, h):
    y, x = np.mgrid[0:h, 0:w]
    warp = (pfbm(rng, w, h, 4, 2) - 0.5) * 0.4
    grain = 0.5 + 0.5 * np.cos(tau * (x / w * 40 + warp * 6))
    crack = np.clip((0.5 + 0.5 * np.cos(tau * (x / w * 9 + warp * 3)) - 0.94) * 16, 0, 1)
    fine = pfbm(rng, w, h, 32, 8, 3)
    tone = 0.75 + 0.2 * grain + 0.15 * (fine - 0.5) - 0.5 * crack
    col = np.array([0.20, 0.185, 0.165])[None, None, :] * tone[..., None]
    relief = np.clip(0.55 + 0.25 * grain - 0.5 * crack + 0.1 * fine, 0, 1)
    return col, relief, np.full((h, w), 0.86), np.clip(0.6 + 0.4 * relief, 0, 1)


def paint_bark(style, seed, size, bark_srgb, moss_amount=0.45, lichen_amount=0.5):
    """Bark sheet arrays {color, normal, orm} with the MOSS/CLEAN/END_GRAIN/DEAD layout."""
    rng = np.random.default_rng(seed)
    bark = lin(bark_srgb)
    top = int(round(size * BARK_TOP))
    half = size // 2
    color = np.zeros((size, size, 3))
    height = np.zeros((size, size))
    rough = np.zeros((size, size))
    ao = np.zeros((size, size))
    normal = np.zeros((size, size, 3))
    tile_seed = int(rng.integers(1 << 30))
    for x0, mossy in ((0, True), (half, False)):
        # Both columns repeat one bark pattern; only the moss column adds the ground gradient.
        col, rel, rgh, occ = _bark_tile(style, np.random.default_rng(tile_seed), half, top, bark,
                                        moss_amount, lichen_amount, mossy)
        color[:top, x0:x0 + half] = col
        height[:top, x0:x0 + half] = rel
        rough[:top, x0:x0 + half] = rgh
        ao[:top, x0:x0 + half] = occ
        normal[:top, x0:x0 + half] = periodic_normal(rel, 3.2 * size / 1024)
    n = size - top
    col, rel, rgh, occ = _end_grain(np.random.default_rng(seed + 1), n, bark)
    color[top:, :n], rough[top:, :n], ao[top:, :n] = col, rgh, occ
    normal[top:, :n] = periodic_normal(rel, 2.0 * size / 1024)
    col, rel, rgh, occ = _dead_wood(np.random.default_rng(seed + 2), size - n, n)
    color[top:, n:], rough[top:, n:], ao[top:, n:] = col, rgh, occ
    normal[top:, n:] = periodic_normal(rel, 2.6 * size / 1024)
    ones = np.ones((size, size, 1))
    return {
        "color": np.concatenate((to_srgb(color), ones), axis=-1).astype(np.float32),
        "normal": np.concatenate((normal, ones), axis=-1).astype(np.float32),
        "orm": _orm(ao, rough).astype(np.float32),
    }


# ----------------------------------------------------------------------------- foliage sheet

class Sheet:
    """A foliage canvas in pixel coordinates (x right, y up)."""

    def __init__(self, size, rng):
        self.n = size
        self.rng = rng
        self.alpha = np.zeros((size, size))
        self.rgb = np.zeros((size, size, 3))
        self.height = np.zeros((size, size))
        self.depth = np.full((size, size), -1.0)
        self.rough = np.full((size, size), 0.68)
        self.fine = pfbm(rng, size, size, 64, 64, 3)
        self.cells = pfbm(rng, size, size, 160, 160, 2)

    def _window(self, x0, y0, reach, clip):
        cx0, cy0, cx1, cy1 = clip
        xs, xe = int(max(cx0, x0 - reach)), int(min(cx1, x0 + reach + 1))
        ys, ye = int(max(cy0, y0 - reach)), int(min(cy1, y0 + reach + 1))
        if xs >= xe or ys >= ye:
            return None
        yy, xx = np.mgrid[ys:ye, xs:xe] + 0.5
        return (slice(ys, ye), slice(xs, xe)), xx, yy

    def _write(self, win, a, col, h, z, rough):
        sl = win
        m = a > 0.01
        if not m.any():
            return
        old_a = self.alpha[sl]
        over = (old_a > 0.5)[..., None]
        blend = np.where(over, col * a[..., None] + self.rgb[sl] * (1 - a[..., None]), col)
        self.rgb[sl] = np.where(m[..., None], blend, self.rgb[sl])
        self.height[sl] = np.where(a > 0.5, h, self.height[sl])
        self.depth[sl] = np.where(a > 0.5, z, self.depth[sl])
        self.rough[sl] = np.where(a > 0.5, rough, self.rough[sl])
        self.alpha[sl] = np.maximum(old_a, a)

    def stem(self, x0, y0, x1, y1, r0, r1, col, z, clip, rough=0.82):
        """Tapered round twig/petiole/rachis segment."""
        reach = max(abs(x1 - x0), abs(y1 - y0)) + max(r0, r1) + 2
        found = self._window((x0 + x1) / 2, (y0 + y1) / 2, reach / 2 + max(r0, r1) + 2, clip)
        if found is None:
            return
        win, xx, yy = found
        dx, dy = x1 - x0, y1 - y0
        l2 = max(dx * dx + dy * dy, 1e-6)
        t = np.clip(((xx - x0) * dx + (yy - y0) * dy) / l2, 0, 1)
        dist = np.hypot(xx - (x0 + dx * t), yy - (y0 + dy * t))
        rad = r0 + (r1 - r0) * t
        a = np.clip(rad - dist + 0.5, 0, 1)
        cyl = np.sqrt(np.clip(1 - (dist / np.maximum(rad, 0.5)) ** 2, 0, 1))
        shade = (0.70 + 0.38 * cyl)[..., None] * (0.9 + 0.2 * self.fine[win][..., None])
        self._write(win, a, col[None, None, :] * shade, z + 0.03 * cyl, z, rough)

    def leaf(self, x0, y0, angle, length, width, shape, base, tip, vein, z, clip, age=0.0, holes=0,
             rough=0.64):
        """One veined leaf from its petiole end (x0, y0) toward `angle` (radians, px units)."""
        found = self._window(x0 + cos(angle) * length / 2, y0 + sin(angle) * length / 2,
                             length / 2 + width + 2, clip)
        if found is None:
            return
        win, xx, yy = found
        ca, sa = cos(angle), sin(angle)
        dx, dy = xx - x0, yy - y0
        t = (dx * ca + dy * sa) / length
        across = -dx * sa + dy * ca
        tc = np.clip(t, 0, 1)
        p, q = shape.get("p", 0.8), shape.get("q", 1.0)
        hw = width * np.power(np.sin(pi * np.power(tc, p)), q)
        if shape.get("asym"):
            hw = hw * np.where(across > 0, 1 + shape["asym"], 1 - shape["asym"])
        if shape.get("serration"):
            teeth = shape.get("teeth", 18)
            hw = hw * (1 - shape["serration"] * (0.5 + 0.5 * np.cos(tau * tc * teeth)))
        inside = hw - np.abs(across)
        a = np.clip(inside + 0.5, 0, 1) * ((t >= 0) & (t <= 1))
        if holes:
            for _ in range(holes):
                ht, hs = self.rng.uniform(0.25, 0.85), self.rng.uniform(-0.5, 0.5)
                hr = self.rng.uniform(0.05, 0.11) * width * 2
                hx = x0 + ca * ht * length - sa * hs * width
                hy = y0 + sa * ht * length + ca * hs * width
                a = a * np.clip((np.hypot(xx - hx, yy - hy) - hr) * 0.8, 0, 1)
        if not (a > 0.01).any():
            return
        wn = np.clip(np.abs(across) / np.maximum(hw, 1e-3), 0, 1)
        rib_w = max(0.9, width * 0.05)
        midrib = np.exp(-(across / rib_w) ** 2) * (1 - 0.55 * tc)
        nveins = shape.get("veins", 9)
        phase = (tc - 0.30 * wn * shape.get("slant", 1.0)) * nveins
        sec = np.power(0.5 + 0.5 * np.cos(tau * phase), 14) * (1 - wn ** 3) * (1 - 0.4 * tc)
        tert = np.clip((self.cells[win] - 0.5) * 3.0, -1, 1)
        grad = np.power(tc, 1.1)[..., None]
        col = base[None, None, :] * (1 - grad) + tip[None, None, :] * grad
        col = col * (0.90 + 0.22 * self.fine[win][..., None] + 0.05 * tert[..., None])
        veins = np.clip(0.75 * midrib + 0.45 * sec, 0, 1)[..., None]
        col = col * (1 - 0.32 * veins) + vein[None, None, :] * 0.32 * veins
        rim = np.clip(1.6 - inside, 0, 1)[..., None]
        band = np.exp(-((inside - 3.0) / 2.0) ** 2)[..., None]
        col = col * (1 - 0.18 * rim) + (tip * 1.15 + 0.004)[None, None, :] * 0.18 * rim
        col = col * (1 - 0.07 * band)
        if age > 0.3:
            spots = np.clip((self.cells[win] - (0.86 - 0.25 * age)) * 9.0, 0, 1) * np.clip(wn * 1.4 - 0.2, 0, 1)
            burn = np.clip((tc - (1.05 - 0.35 * age)) * 6.0, 0, 1) + np.clip((wn - 0.93) * 12, 0, 1) * age
            necro = np.clip(spots + burn, 0, 1)[..., None] * min(1.0, age)
            col = col * (1 - necro) + np.array([0.085, 0.055, 0.020]) * necro
        col = col * (0.92 + 0.08 * (1 - wn[..., None]))
        h = z + 0.05 * (1 - wn * wn) - 0.025 * midrib - 0.010 * sec + 0.004 * tert
        rgh = np.clip(rough + 0.05 * veins[..., 0] + 0.04 * (self.fine[win] - 0.5), 0.55, 0.80)
        self._write(win, a, col, h, z, rgh)

    def finish(self, ao_strength=2.2, normal_strength=3.0):
        alpha = self.alpha
        opaque = alpha > 0.5
        depth = np.where(opaque, self.depth, 0.0)
        cover = box_blur(opaque.astype(np.float64), 5)
        avg = box_blur(depth, 5) / np.maximum(cover, 1e-3)
        ao = np.clip(1.0 - ao_strength * np.clip(avg - depth, 0, 1), 0.55, 1.0)
        ao = np.where(opaque, ao * (0.80 + 0.20 * np.clip(self.depth, 0, 1)), 1.0)
        rgb = self.rgb * (0.80 + 0.20 * ao[..., None])
        h = np.where(opaque, self.height, 0.0)
        normal = ba._normal_from_height(h, strength=normal_strength * self.n / 1024)
        rgba = ba.dilate_rgb_over_alpha(np.dstack((rgb, alpha)), steps=16)
        ones = np.ones((self.n, self.n, 1))
        return {
            "color": np.dstack((to_srgb(rgba[..., :3]), alpha)).astype(np.float32),
            "normal": np.concatenate((normal, ones), axis=-1).astype(np.float32),
            "orm": _orm(ao, np.where(opaque, self.rough, 0.7)).astype(np.float32),
        }


def _px(sheet, region):
    u0, v0, u1, v1 = region
    n = sheet.n
    return (u0 * n, v0 * n, u1 * n, v1 * n)


def twig_strip(sheet, twig_lin):
    """Tileable fine bark along the bottom rows of the foliage sheet."""
    n = sheet.n
    rows = int(round(n * TWIG_TOP))
    rng = np.random.default_rng(int(sheet.rng.integers(1 << 30)))
    y, x = np.mgrid[0:rows, 0:n]
    warp = (pfbm(rng, n, rows, 16, 2) - 0.5) * 0.4
    streak = 0.5 + 0.5 * np.cos(tau * (y / rows * 3 + warp * 2))
    lent = np.clip((pfbm(rng, n, rows, 160, 4, 2) - 0.72) * 6, 0, 1)
    tone = 0.75 + 0.25 * streak - 0.2 * lent + 0.15 * (pfbm(rng, n, rows, 32, 4) - 0.5)
    sheet.rgb[:rows] = twig_lin[None, None, :] * tone[..., None]
    sheet.alpha[:rows] = 1.0
    sheet.height[:rows] = 0.3 + 0.1 * streak
    sheet.depth[:rows] = 1.0
    sheet.rough[:rows] = 0.84


def _tint(rng, col, spread=0.12):
    jitter = 1.0 + rng.uniform(-spread, spread, 3) * np.array([0.8, 0.5, 0.9])
    return col * rng.uniform(0.86, 1.14) * jitter


def _leaf_tone(kind, pal, rng):
    """Base, tip and vein colors, age, holes and roughness for one leaf of a spray."""
    if kind == "young":
        return pal["young"], pal["young_tip"], pal["vein"], 0.0, 0, 0.57, 0.80
    if kind == "old":
        aged = rng.random() < 0.5
        return (pal["deep"], pal["old"], pal["vein"], rng.uniform(0.3, 1.0) if aged else 0.0,
                int(rng.integers(1, 3)) if rng.random() < 0.35 else 0, 0.70, 1.0)
    if kind == "sun":
        return pal["mid"], pal["tip"], pal["vein"], 0.0, 0, 0.63, 1.0
    return pal["deep"], pal["mid"], pal["vein"], 0.0, 0, 0.66, 1.0


def spray(sheet, region, pal, rng, kind="mature", shape=None, leaf_len=0.22, leaf_w=0.048, side_twigs=4,
          per_twig=5, twig_w=0.012):
    """A leafy branch end filling `region`: a main twig, alternate side twigs, alternate leaves.

    Leaves overlap in depth order so the sheet reads as a dense clump with small light gaps.
    """
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    shape = shape or {"p": 0.78, "q": 1.05, "veins": 9, "asym": 0.06}
    twig = pal["twig"]
    bx, by = x0 + w * 0.5, y0 + h * 0.02
    tx, ty = bx + w * rng.uniform(-0.05, 0.05), y0 + h * 0.76
    twigs = [(bx, by, tx, ty, w * twig_w, 0.0)]
    for i in range(side_twigs):
        f = 0.22 + 0.55 * i / max(side_twigs - 1, 1)
        side = -1 if i % 2 else 1
        sx, sy = bx + (tx - bx) * f, by + (ty - by) * f
        ang = pi / 2 - side * rng.uniform(0.55, 0.85)
        ln = h * (0.46 - 0.24 * f) * rng.uniform(0.9, 1.1)
        twigs.append((sx, sy, sx + cos(ang) * ln, sy + sin(ang) * ln, w * twig_w * 0.65, f))
    for x_a, y_a, x_b, y_b, r, _ in twigs:
        sheet.stem(x_a, y_a, x_b, y_b, r, r * 0.35, twig, 0.02, clip)
    leaves = []
    for x_a, y_a, x_b, y_b, r, f0 in twigs:
        tang = np.arctan2(y_b - y_a, x_b - x_a)
        count = per_twig + (3 if f0 == 0.0 else 0)
        for k in range(count):
            g = (k + 0.7) / (count + 0.2)
            side = -1 if k % 2 else 1
            lx, ly = x_a + (x_b - x_a) * g, y_a + (y_b - y_a) * g
            ang = tang - side * rng.uniform(0.55, 1.0) * (1.0 - 0.35 * g)
            size = (0.80 + 0.30 * np.sin(pi * min(1.0, g * 1.1))) * (1.0 - 0.25 * f0) * rng.uniform(0.85, 1.12)
            leaves.append((rng.uniform(0, 0.6) + 0.4 * g, lx, ly, ang, size))
        leaves.append((0.9 + rng.uniform(0, 0.1), x_b, y_b, tang + rng.uniform(-0.15, 0.15), 0.9 * (1.0 - 0.2 * f0)))
    leaves.sort(key=lambda item: item[0])
    for z, lx, ly, ang, size in leaves:
        base, tip, vein, age, holes, rough, scale = _leaf_tone(kind, pal, rng)
        length, width = h * leaf_len * size * scale, w * leaf_w * size * scale
        b, t = _tint(rng, base), _tint(rng, tip)
        sheet.stem(lx, ly, lx + cos(ang) * length * 0.09, ly + sin(ang) * length * 0.09, width * 0.11,
                   width * 0.08, twig * 1.25, 0.05 + 0.9 * z, clip)
        sheet.leaf(lx + cos(ang) * length * 0.07, ly + sin(ang) * length * 0.07, ang, length, width, shape,
                   b, t, vein, 0.08 + 0.9 * z, clip, age=age, holes=holes, rough=rough)


def palette(leaf_srgb, alt_srgb, twig_srgb, desaturate=0.18):
    """Natural linear leaf palette from two display colors (moderately desaturated)."""
    a, b = lin(leaf_srgb), lin(alt_srgb)

    def calm(c, k=desaturate):
        luma = float(np.dot(c, [0.2126, 0.7152, 0.0722]))
        return c * (1 - k) + luma * k

    return {
        "deep": calm(a * np.array([0.78, 0.82, 0.74])),
        "mid": calm(a * 0.55 + b * 0.55),
        "tip": calm(b * np.array([1.12, 1.10, 0.92])),
        "vein": calm(b * np.array([1.35, 1.30, 1.00]) + 0.01),
        "young": calm(b * np.array([1.30, 1.22, 0.70]) + np.array([0.012, 0.010, 0.0])),
        "young_tip": calm(b * np.array([1.55, 1.30, 0.60]) + np.array([0.030, 0.012, 0.0])),
        "old": calm(a * np.array([1.6, 1.25, 0.55]) + np.array([0.02, 0.012, 0.0])),
        "twig": lin(twig_srgb),
    }


def frond(sheet, region, pal, rng, pinnae=17, dead=False, young=False, width=0.050):
    """A pinnate fern frond: rachis from the bottom to the tip with tapering serrated pinnae."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx = x0 + w * 0.5
    rachis = pal["twig"] * (0.75 if dead else 1.0)
    sheet.stem(cx, y0 + h * 0.01, cx, y0 + h * 0.97, w * 0.016, w * 0.005, rachis, 0.2, clip)
    for i in range(pinnae):
        t = 0.06 + 0.90 * i / (pinnae - 1)
        span = w * 0.47 * np.sin(pi * (0.10 + 0.86 * t)) ** 0.8 * (1.08 - 0.30 * t)
        pw = max(2.0, w * width * (1 - 0.45 * t))
        for side in (-1, 1):
            ang = pi / 2 - side * (1.20 - 0.45 * t) + rng.uniform(-0.05, 0.05)
            py = y0 + h * t + side * h * 0.006
            if dead:
                b, tp, v = pal["dead"], pal["dead_tip"], pal["dead"] * 1.2
                age = rng.uniform(0.3, 1.0)
            elif young:
                b, tp, v = pal["young"], pal["young_tip"], pal["vein"]
                age = 0.0
            else:
                b, tp, v = pal["deep"], pal["tip"], pal["vein"]
                age = 0.6 if rng.random() < 0.08 else 0.0
            b, tp = _tint(rng, b, 0.08), _tint(rng, tp, 0.08)
            sheet.leaf(cx, py, ang, span, pw, {"p": 0.55, "q": 0.9, "veins": 14, "serration": 0.22,
                                                "teeth": 16, "slant": 0.4},
                       b, tp, v, 0.3 + 0.5 * t, clip, age=age, holes=int(dead) * int(rng.integers(0, 2)),
                       rough=0.66 if not dead else 0.78)


def palmate(sheet, region, pal, rng, lobes=9, under=False, young=False):
    """A peltate, deeply palmately lobed Cecropia leaf seen from above (or its pale underside)."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx, cy = x0 + w * 0.5, y0 + h * 0.46
    rng_state = np.random.default_rng(int(rng.integers(1 << 30)))
    reach = min(w, h) * 0.47
    for k in range(lobes):
        ang = pi / 2 + (k - (lobes - 1) / 2) * (tau / lobes) + rng_state.uniform(-0.06, 0.06)
        size = 1.0 - 0.30 * abs(k - (lobes - 1) / 2) / ((lobes - 1) / 2)
        length = reach * size * rng_state.uniform(0.94, 1.04)
        width = reach * 0.21 * size
        if under:
            b, t, v = pal["under"], pal["under_tip"], pal["under_vein"]
        elif young:
            b, t, v = pal["young"], pal["young_tip"], pal["vein"]
        else:
            b, t, v = pal["deep"], pal["mid"], pal["vein"]
        b, t = _tint(rng_state, b, 0.06), _tint(rng_state, t, 0.06)
        sheet.leaf(cx, cy, ang, length, width, {"p": 1.25, "q": 0.72, "veins": 18, "serration": 0.02,
                                                 "teeth": 34, "slant": 0.9},
                   b, t, v, 0.4 + 0.03 * (k % 3), clip, age=0.0, rough=0.72 if under else 0.62)
    hub = np.array(pal["under_vein"] if under else pal["vein"]) * 0.9
    sheet.stem(cx - 2, cy, cx + 2, cy, reach * 0.05, reach * 0.05, hub, 0.6, clip)


def needle_tuft(sheet, region, pal, rng, shoots=6, young=False):
    """Araucaria branchlet: stout shoots densely clothed in stiff, forward-pointing scale-needles."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx = x0 + w * 0.5
    paths = [(cx, y0 + h * 0.02, cx + w * rng.uniform(-0.04, 0.04), y0 + h * 0.86, 1.0)]
    for i in range(shoots - 1):
        side = -1 if i % 2 else 1
        f = 0.18 + 0.62 * i / max(shoots - 2, 1)
        sx, sy = cx, y0 + h * (0.02 + 0.84 * f)
        ang = pi / 2 - side * rng.uniform(0.60, 0.95)
        ln = h * (0.50 - 0.28 * f) * rng.uniform(0.9, 1.1)
        paths.append((sx, sy, sx + cos(ang) * ln, sy + sin(ang) * ln, 0.85))
    for xa, ya, xb, yb, scale in paths:
        sheet.stem(xa, ya, xb, yb, w * 0.016 * scale, w * 0.008 * scale, pal["twig"], 0.05, clip)
    needles = []
    for xa, ya, xb, yb, scale in paths:
        tang = np.arctan2(yb - ya, xb - xa)
        length = np.hypot(xb - xa, yb - ya)
        count = int(length / (h * 0.012))
        for k in range(count):
            g = 0.10 + 0.90 * k / max(count - 1, 1)
            px, py = xa + (xb - xa) * g, ya + (yb - ya) * g
            ang = tang + (-1 if k % 2 else 1) * rng.uniform(0.35, 0.95)
            ln = h * 0.13 * scale * (0.70 + 0.30 * np.sin(pi * min(1.0, g * 1.2))) * rng.uniform(0.85, 1.15)
            needles.append((rng.uniform(0, 1), px, py, ang, ln, g))
    needles.sort(key=lambda item: item[0])
    for z, px, py, ang, ln, g in needles:
        fresh = young and g > 0.7
        b = pal["young"] if fresh else pal["deep"]
        t = pal["young_tip"] if fresh else pal["tip"]
        sheet.leaf(px, py, ang, ln, ln * 0.11, {"p": 0.40, "q": 1.3, "veins": 2, "slant": 0.0},
                   _tint(rng, b, 0.10), _tint(rng, t, 0.10), pal["vein"], 0.1 + 0.85 * z, clip, rough=0.62)


def blades(sheet, region, pal, rng, count=14, dry_every=0, width=0.035, curve=0.25):
    """Grass/sedge clump: tapering ribbed blades from the bottom edge (side view)."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    for i in range(count):
        bx = x0 + w * (0.30 + 0.40 * rng.random())
        ang = pi / 2 + rng.uniform(-0.45, 0.45) * curve * 2
        ln = h * rng.uniform(0.62, 0.97)
        bw = w * width * rng.uniform(0.7, 1.2)
        dry = dry_every and i % dry_every == dry_every - 1
        b = pal["dry"] if dry else pal["deep"]
        t = pal["dry_tip"] if dry else pal["tip"]
        sheet.leaf(bx, y0 + 1, ang, ln, bw, {"p": 0.18, "q": 0.55, "veins": 2, "slant": 0.0},
                   _tint(rng, b, 0.1), _tint(rng, t, 0.1), pal["vein"], 0.2 + 0.6 * rng.random(), clip,
                   age=0.7 if dry else 0.0, rough=0.70)


# ----------------------------------------------------------------------------- ground cover

def ground_palette(base_srgb, tip_srgb, stalk_srgb=(0.30, 0.30, 0.14), desaturate=0.15):
    """Leaf palette for small ground cover from a recipe's base and tip display colors."""
    pal = palette(base_srgb, tip_srgb, stalk_srgb, desaturate)
    pal["dry"] = lin((0.40, 0.33, 0.16))
    pal["dry_tip"] = lin((0.60, 0.51, 0.29))
    pal["dead"] = lin((0.30, 0.20, 0.10))
    pal["dead_tip"] = lin((0.42, 0.31, 0.16))
    return pal


def seed_culms(sheet, region, pal, rng, count=3):
    """Flowering grass culms: thin straw stems ending in loose nodding spikelet panicles."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    for _ in range(count):
        bx = x0 + w * (0.35 + 0.30 * rng.random())
        tx, ty = bx + w * rng.uniform(-0.14, 0.14), y0 + h * rng.uniform(0.82, 0.97)
        sheet.stem(bx, y0 + 1, tx, ty, w * 0.007, w * 0.004, pal["dry"] * 1.1, 0.7, clip, rough=0.72)
        for k in range(10):
            g = 0.55 + 0.45 * k / 9
            px, py = bx + (tx - bx) * g, y0 + 1 + (ty - y0 - 1) * g
            ang = pi / 2 + (-1 if k % 2 else 1) * rng.uniform(0.35, 0.8)
            ln = h * 0.055 * (1.25 - 0.5 * g)
            sheet.leaf(px, py, ang, ln, ln * 0.20, {"p": 0.5, "q": 0.9, "veins": 2, "slant": 0.0},
                       _tint(rng, pal["dry"], 0.08), _tint(rng, pal["dry_tip"], 0.08), pal["dry"],
                       0.75 + 0.05 * rng.random(), clip, rough=0.72)


def basal_leaf(sheet, region, pal, rng, old=False):
    """One broad lanceolate rosette leaf from its short petiole at the bottom edge."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx = x0 + w * 0.5
    sheet.stem(cx, y0 + 1, cx, y0 + h * 0.12, w * 0.030, w * 0.024, pal["twig"], 0.2, clip)
    tip = pal["old"] if old else pal["tip"]
    sheet.leaf(cx, y0 + h * 0.08, pi / 2 + rng.uniform(-0.03, 0.03), h * 0.90, w * 0.44,
               {"p": 0.62, "q": 0.85, "veins": 11, "asym": 0.05, "serration": 0.04, "teeth": 22, "slant": 1.2},
               _tint(rng, pal["deep"], 0.05), _tint(rng, tip, 0.05), pal["vein"], 0.4, clip,
               age=0.65 if old else 0.0, holes=1 if old else 0, rough=0.64)


def blossom(sheet, region, petal_srgb, rng, petals=8, centre_srgb=(0.85, 0.58, 0.08), open_=1.0):
    """Wildflower seen from above: veined obovate petals around a domed stamen disc."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx, cy = x0 + w * 0.5, y0 + h * 0.5
    reach = min(w, h) * 0.47
    petal, centre = lin(petal_srgb), lin(centre_srgb)
    base, tip, vein = petal * 0.78 + centre * 0.10, petal * 1.02, petal * 0.84
    phase = rng.uniform(0, tau)
    for k in range(petals):
        ang = phase + k * tau / petals + rng.uniform(-0.08, 0.08)
        ln = reach * rng.uniform(0.86, 1.0) * open_
        sheet.leaf(cx, cy, ang, ln, ln * 0.26, {"p": 0.55, "q": 0.7, "veins": 5, "slant": 0.2},
                   _tint(rng, base, 0.04), _tint(rng, tip, 0.04), vein, 0.3 + 0.02 * (k % 2), clip, rough=0.60)
    for _ in range(70):
        r = reach * 0.17 * np.sqrt(rng.random())
        a = rng.uniform(0, tau)
        px, py = cx + cos(a) * r, cy + sin(a) * r
        dot = reach * 0.028
        sheet.stem(px - 0.5, py, px + 0.5, py, dot, dot, _tint(rng, centre, 0.12),
                   0.7 + 0.1 * (1 - r / (reach * 0.17)), clip, rough=0.70)


def lily_pad(sheet, region, pal, rng, notch=0.40, under=False):
    """Floating notched water-lily pad from above: radial forking veins, waxy sheen, blemishes."""
    x0, y0, x1, y1 = _px(sheet, region)
    w, h = x1 - x0, y1 - y0
    clip = (x0, y0, x1, y1)
    cx, cy = x0 + w * 0.5, y0 + h * 0.5
    radius = min(w, h) * 0.485
    win, xx, yy = sheet._window(cx, cy, radius + 2, clip)
    dx, dy = xx - cx, yy - cy
    r = np.hypot(dx, dy)
    ang = np.arctan2(dy, dx)
    rel = (ang - pi / 2 + pi) % tau - pi
    phase = rng.uniform(0, tau)
    edge = radius * (0.965 + 0.02 * np.sin(ang * 7 + phase) + 0.012 * np.sin(ang * 17 + 2 * phase))
    disc = np.clip(edge - r + 0.5, 0, 1)
    cut = np.clip((np.abs(rel) - notch * 0.5) * r + 0.5, 0, 1)
    a = disc * np.where(r < 1.5, 1.0, cut)
    rn = np.clip(r / radius, 0, 1)
    primary = np.power(0.5 + 0.5 * np.cos(ang * 19 + phase), 28) * np.clip(rn * 3, 0, 1)
    fork = np.power(0.5 + 0.5 * np.cos(ang * 38 + 2 * phase + 1.5 * np.sin(rn * 5)), 34) * np.clip(rn * 2 - 0.6, 0, 1)
    veins = np.clip(primary + 0.6 * fork, 0, 1)
    tert = np.clip((sheet.cells[win] - 0.5) * 3.0, -1, 1)
    if under:
        base, tip = lin((0.36, 0.16, 0.14)), lin((0.46, 0.24, 0.16))
    else:
        base, tip = pal["deep"], pal["mid"]
    col = base[None, None, :] * (1 - rn[..., None]) + tip[None, None, :] * rn[..., None]
    col = col * (0.92 + 0.16 * sheet.fine[win][..., None] + 0.04 * tert[..., None])
    vein_col = (lin((0.52, 0.30, 0.20)) if under else pal["vein"])[None, None, :]
    col = col * (1 - 0.30 * veins[..., None]) + vein_col * 0.30 * veins[..., None]
    rim = np.clip(1.0 - (edge - r) / (radius * 0.05), 0, 1)[..., None]
    rim_col = lin((0.50, 0.28, 0.14)) if not under else lin((0.40, 0.14, 0.12))
    col = col * (1 - 0.45 * rim) + rim_col[None, None, :] * 0.45 * rim
    spots = np.clip((sheet.cells[win] - 0.88) * 9.0, 0, 1) * np.clip(rn * 1.5 - 0.3, 0, 1)
    col = col * (1 - 0.6 * spots[..., None]) + lin((0.22, 0.15, 0.06))[None, None, :] * 0.6 * spots[..., None]
    height = 0.30 + 0.03 * rn - (0.02 if not under else -0.03) * veins + 0.004 * tert + 0.02 * rim[..., 0]
    sheet._write(win, a, col, height, 0.4, np.where(veins > 0.5, 0.62, 0.56))


def velvet(sheet, region, srgb, rng):
    """Tileable cattail spike: a dense brown velvet of tiny packed flowers (fills the region)."""
    x0, y0, x1, y1 = (int(round(v)) for v in _px(sheet, region))
    w, h = x1 - x0, y1 - y0
    local = np.random.default_rng(int(rng.integers(1 << 30)))
    fine = pfbm(local, w, h, max(4, w // 3), max(4, h // 3), 2)
    blot = pfbm(local, w, h, 4, 8, 3)
    tone = 0.66 + 0.48 * fine + 0.30 * (blot - 0.5)
    sheet.rgb[y0:y1, x0:x1] = lin(srgb)[None, None, :] * tone[..., None]
    sheet.alpha[y0:y1, x0:x1] = 1.0
    sheet.height[y0:y1, x0:x1] = 0.3 + 0.15 * fine
    sheet.depth[y0:y1, x0:x1] = 1.0
    sheet.rough[y0:y1, x0:x1] = 0.80
