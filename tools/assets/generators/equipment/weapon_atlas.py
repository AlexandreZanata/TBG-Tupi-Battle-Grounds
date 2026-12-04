"""Pack weapon UV islands at one physical texel density and paint them (ART-009, ART-015).

Islands keep their size in meters; the packer finds the largest pixels-per-
meter that fits every island (scaled by its part's first-person importance)
into the atlas, laying long islands horizontally. Painting runs per island on
its rectangle plus a bleed margin, so mip levels never pull in a neighbour.
"""

import numpy as np

from .weapon_surfaces import PAINTERS


class Placement:
    """Where one island lives in the atlas, in pixels (rows bottom-up as Blender stores them)."""

    def __init__(self, x, y, w, h, scale, rotated, island):
        self.x, self.y, self.w, self.h = x, y, w, h
        self.scale, self.rotated, self.island = scale, rotated, island

    def uv(self, u, v, size):
        """Island-local meters -> atlas UV in [0, 1]."""
        if self.rotated:
            px = self.x + (self.island.height - v) * self.scale
            py = self.y + u * self.scale
        else:
            px = self.x + u * self.scale
            py = self.y + v * self.scale
        return (min(max(px / size, 0.0), 1.0), min(max(py / size, 0.0), 1.0))


def _try(islands, size, gutter, density):
    """Skyline bottom-left packing; each island may lie either way, the lower top wins."""
    rects = []
    for index, island in enumerate(islands):
        scale = density * island.importance
        w = int(np.ceil(island.width * scale)) + 1
        h = int(np.ceil(island.height * scale)) + 1
        rects.append((max(w, h) * min(w, h), w, h, index, scale))
    rects.sort(key=lambda item: (-max(item[1], item[2]), -item[0], item[3]))
    skyline = [(gutter, gutter, size - 2 * gutter)]  # (x, y, width) segments
    placements = [None] * len(islands)
    for _, w, h, index, scale in rects:
        best = None
        for rotated, (rw, rh) in ((h > w, (max(w, h), min(w, h))), (h <= w, (min(w, h), max(w, h)))):
            spot = _skyline_spot(skyline, rw + gutter, rh + gutter, size)
            if spot and (best is None or spot[1] + rh < best[1] + best[3]):
                best = (spot[0], spot[1], rw, rh, rotated, spot[2])
        if best is None:
            return None
        x, y, rw, rh, rotated, _ = best
        placements[index] = Placement(x, y, rw, rh, scale, rotated, islands[index])
        skyline = _skyline_add(skyline, x, y + rh + gutter, rw + gutter)
    return placements


def _skyline_spot(skyline, w, h, size):
    best = None
    for start in range(len(skyline)):
        x = skyline[start][0]
        if x + w > size:
            break
        top, covered, k = 0, 0, start
        while covered < w and k < len(skyline):
            top = max(top, skyline[k][1])
            covered += skyline[k][2] if k > start else skyline[k][0] + skyline[k][2] - x
            k += 1
        if covered < w or top + h > size:
            continue
        if best is None or top < best[1] or (top == best[1] and x < best[0]):
            best = (x, top, start)
    return best


def _skyline_add(skyline, x, top, w):
    out = []
    for sx, sy, sw in skyline:
        end = sx + sw
        if end <= x or sx >= x + w:
            out.append((sx, sy, sw))
            continue
        if sx < x:
            out.append((sx, sy, x - sx))
        if end > x + w:
            out.append((x + w, sy, end - x - w))
    out.append((x, top, w))
    out.sort()
    merged = []
    for segment in out:
        if merged and merged[-1][1] == segment[1] and merged[-1][0] + merged[-1][2] == segment[0]:
            merged[-1] = (merged[-1][0], merged[-1][1], merged[-1][2] + segment[2])
        else:
            merged.append(segment)
    return merged


def pack(islands, size, gutter):
    """Return (pixels per meter at importance 1, placements)."""
    low, high, best = 1.0, 50000.0, None
    for _ in range(48):
        middle = (low * high) ** 0.5
        trial = _try(islands, size, gutter, middle)
        if trial is None:
            high = middle
        else:
            low, best = middle, trial
    if best is None:
        raise ValueError("weapon islands do not fit the atlas")
    return low, best


def _outline_distance(u, v, outline):
    """Distance in meters from each texel to the polygon boundary of a planar island."""
    best = np.full(u.shape, np.inf)
    count = len(outline)
    for i in range(count):
        ax, ay = outline[i]
        bx, by = outline[(i + 1) % count]
        dx, dy = bx - ax, by - ay
        length = dx * dx + dy * dy
        t = np.clip(((u - ax) * dx + (v - ay) * dy) / max(length, 1e-12), 0.0, 1.0)
        best = np.minimum(best, np.hypot(u - (ax + t * dx), v - (ay + t * dy)))
    return best


def _blur(field):
    out = field.copy()
    for axis in (0, 1):
        out = 0.25 * np.roll(out, 1, axis) + 0.5 * out + 0.25 * np.roll(out, -1, axis)
    return out


def _island_context(placement, size, bleed, appearance, seed, index):
    island = placement.island
    x0, x1 = max(placement.x - bleed, 0), min(placement.x + placement.w + bleed, size)
    y0, y1 = max(placement.y - bleed, 0), min(placement.y + placement.h + bleed, size)
    py, px = np.mgrid[y0:y1, x0:x1].astype(np.float64) + 0.5
    if placement.rotated:
        u = (py - placement.y) / placement.scale
        v = island.height - (px - placement.x) / placement.scale
    else:
        u = (px - placement.x) / placement.scale
        v = (py - placement.y) / placement.scale
    # Chunks of one long wall share a pattern id and continue its v, so seams vanish.
    pattern = island.params.get("pattern", index)
    v = v + island.params.get("v_offset", 0.0)
    ctx = {"u": u, "v": v, "width": island.width, "height": island.params.get("length", island.height),
           "kind": island.kind, "params": island.params, "appearance": appearance, "seed": seed + 7919 * pattern,
           "rng": np.random.default_rng(seed + 104729 * pattern), "scale": placement.scale}
    index = pattern
    if island.kind == "loft":
        stations = island.params["perimeter"]
        perimeter = np.interp(v, [s[0] for s in stations], [s[1] for s in stations])
        fraction = u / island.width
        theta = 2.0 * np.pi * fraction
        radius = perimeter / (2.0 * np.pi)
        # Painters see centred arc length in meters; texels around are denser on narrow rings.
        ctx.update(u=(island.width - perimeter) * 0.5 + fraction * perimeter, perimeter=perimeter, theta=theta,
                   p=(radius * np.cos(theta), radius * np.sin(theta), v + 0.37 * index),
                   around=island.width / np.maximum(perimeter, 1e-6))
    else:
        ctx["p"] = (u + 0.53 * index, v, np.full(u.shape, 0.29 * index))
        if "outline" in island.params:
            ctx["edge_distance"] = _outline_distance(u, v, island.params["outline"])
    return ctx, (slice(y0, y1), slice(x0, x1))


def paint(placements, size, gutter, appearance, seed):
    """Paint every island; return color (linear RGB), normal (encoded), roughness, metallic."""
    color = np.full((size, size, 3), 0.18)
    normal = np.zeros((size, size, 3))
    normal[..., 2] = 1.0
    rough = np.full((size, size), 0.6)
    metal = np.zeros((size, size))
    bleed = gutter // 2
    for index, placement in enumerate(placements):
        ctx, window = _island_context(placement, size, bleed, appearance, seed, index)
        c, h, r, m = PAINTERS[placement.island.material](ctx)
        h = _blur(np.asarray(h, dtype=np.float64) * np.ones_like(ctx["u"]))
        gy, gx = np.gradient(h)
        # Pixels per meter along each atlas axis: lofts pack more texels around narrow rings.
        around = ctx.get("around", 1.0) * placement.scale
        along = placement.scale
        kx, ky = (along, around) if placement.rotated else (around, along)
        n = np.stack((-gx * kx, -gy * ky, np.ones_like(h)), axis=-1)
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        color[window] = np.clip(c, 0.0, 1.0)
        normal[window] = n
        rough[window] = r
        metal[window] = m
    return color, normal * 0.5 + 0.5, rough, metal


def downsample(array, size):
    factor = array.shape[0] // size
    if factor <= 1:
        return array
    shape = (size, factor, size, factor) + array.shape[2:]
    return array.reshape(shape).mean(axis=(1, 3))


def renormalize(encoded):
    vec = encoded * 2.0 - 1.0
    vec /= np.maximum(np.linalg.norm(vec, axis=-1, keepdims=True), 1e-6)
    return vec * 0.5 + 0.5
