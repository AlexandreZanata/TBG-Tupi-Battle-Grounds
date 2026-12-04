"""Procedural botanical painting in UV units: strokes, blades, fans and pinnate fronds (numpy).

The canvas stores rows bottom-up (row 0 is V = 0, Blender's image order). Every primitive
rasterises only inside its own bounding window, writes anti-aliased coverage, a height
relief (later turned into the normal map and cavity occlusion) and a roughness value.
"""

from math import atan2, ceil, cos, floor, pi, sin

import numpy as np


def smooth(x):
    return x * x * (3.0 - 2.0 * x)


def periodic_noise(rng, size, cells_x, cells_y=None):
    """Tileable value noise in [0, 1] (wraps on both axes)."""
    cells_y = cells_y or cells_x
    grid = rng.random((cells_y, cells_x))
    x = np.arange(size) / size * cells_x
    y = np.arange(size) / size * cells_y
    xi, yi = np.floor(x).astype(int), np.floor(y).astype(int)
    xs, ys = smooth(x - xi), smooth(y - yi)
    x1, y1 = (xi + 1) % cells_x, (yi + 1) % cells_y
    top = grid[yi][:, xi] * (1 - xs) + grid[yi][:, x1] * xs
    bottom = grid[y1][:, xi] * (1 - xs) + grid[y1][:, x1] * xs
    return (top * (1 - ys)[:, None] + bottom * ys[:, None]).astype(np.float32)


def fbm(rng, size, cells, octaves=4, stretch=1.0):
    """Tileable fractal noise; `stretch` > 1 elongates features along V (bark fibres)."""
    total, weight, norm = np.zeros((size, size), np.float32), 1.0, 0.0
    for octave in range(octaves):
        cx = max(1, int(cells * 2 ** octave))
        cy = max(1, int(cells * 2 ** octave / stretch))
        total += periodic_noise(rng, size, cx, cy) * weight
        norm += weight
        weight *= 0.5
    return total / norm


def blur(array, radius):
    """Separable wrap-around box blur applied twice (close to a Gaussian)."""
    out = array
    for _ in range(2):
        for axis in (0, 1):
            acc = np.zeros_like(out)
            for shift in range(-radius, radius + 1):
                acc += np.roll(out, shift, axis=axis)
            out = acc / (2 * radius + 1)
    return out


class Canvas:
    """Colour, coverage, relief and roughness layers of one square atlas."""

    def __init__(self, size, rng):
        self.n = size
        self.rng = rng
        self.alpha = np.zeros((size, size), np.float32)
        self.rgb = np.zeros((size, size, 3), np.float32)
        self.height = np.zeros((size, size), np.float32)
        self.rough = np.full((size, size), 0.72, np.float32)
        self.grain = fbm(rng, size, 48, octaves=3)
        self.layer = 0.0
        self.clip = (0.0, 0.0, 1.0, 1.0)

    def clipped(self, box):
        """Restrict painting to one tile so neighbouring tiles never bleed into each other."""
        canvas = self

        class _Clip:
            def __enter__(self):
                self.saved = canvas.clip
                inset = 2.0 / canvas.n
                canvas.clip = (box[0] + inset, box[1] + inset, box[2] - inset, box[3] - inset)

            def __exit__(self, *exc):
                canvas.clip = self.saved

        return _Clip()

    def fill(self, box, color, height=0.0, rough=0.75, noise=0.15):
        """Opaque rectangle (bark strips used by twigs and stems inside the atlas)."""
        n = self.n
        sl = (slice(int(box[1] * n), int(box[3] * n)), slice(int(box[0] * n), int(box[2] * n)))
        grain = self.grain[sl]
        self.rgb[sl] = np.asarray(color, np.float32) * (1.0 - noise + 2 * noise * grain)[..., None]
        self.height[sl] = height + 0.01 * grain
        self.rough[sl] = rough
        self.alpha[sl] = 1.0

    def window(self, umin, vmin, umax, vmax):
        n = self.n
        umin, vmin = max(umin, self.clip[0]), max(vmin, self.clip[1])
        umax, vmax = min(umax, self.clip[2]), min(vmax, self.clip[3])
        x0, x1 = max(int(self.clip[0] * n), int(floor(umin * n)) - 1), min(int(ceil(self.clip[2] * n)), int(ceil(umax * n)) + 1)
        y0, y1 = max(int(self.clip[1] * n), int(floor(vmin * n)) - 1), min(int(ceil(self.clip[3] * n)), int(ceil(vmax * n)) + 1)
        if x0 >= x1 or y0 >= y1:
            return None
        u = (np.arange(x0, x1) + 0.5) / n
        v = (np.arange(y0, y1) + 0.5) / n
        uu, vv = np.meshgrid(u, v)
        return (slice(y0, y1), slice(x0, x1)), uu, vv

    def _write(self, sl, cover, rgb, height, rough):
        mask = cover > 0.0
        if not mask.any():
            return
        a = self.alpha[sl]
        c = cover[..., None]
        self.rgb[sl] = np.where(mask[..., None], self.rgb[sl] * (1 - c) + rgb * c, self.rgb[sl])
        self.height[sl] = np.where(mask, self.height[sl] * (1 - cover) + height * cover, self.height[sl])
        self.rough[sl] = np.where(mask, self.rough[sl] * (1 - cover) + rough * cover, self.rough[sl])
        self.alpha[sl] = np.maximum(a, cover)

    def stroke(self, a, b, r0, r1, color, relief=0.02, rough=0.7, shade=0.35):
        """Tapered rounded segment (rachis, petiole, twig) with cylindrical shading."""
        self.layer += 1e-5
        pad = max(r0, r1) + 1.5 / self.n
        win = self.window(min(a[0], b[0]) - pad, min(a[1], b[1]) - pad, max(a[0], b[0]) + pad, max(a[1], b[1]) + pad)
        if win is None:
            return
        sl, uu, vv = win
        dx, dy = b[0] - a[0], b[1] - a[1]
        l2 = max(dx * dx + dy * dy, 1e-12)
        t = np.clip(((uu - a[0]) * dx + (vv - a[1]) * dy) / l2, 0.0, 1.0)
        dist = np.hypot(uu - (a[0] + dx * t), vv - (a[1] + dy * t))
        rad = np.maximum(r0 + (r1 - r0) * t, 0.35 / self.n)
        cover = np.clip((rad - dist) * self.n + 0.5, 0.0, 1.0)
        cyl = np.sqrt(np.clip(1.0 - (dist / rad) ** 2, 0.0, 1.0))
        col = np.asarray(color, np.float32)[None, None, :] * (1.0 - shade + shade * cyl)[..., None]
        col = col * (0.9 + 0.2 * self.grain[sl])[..., None]
        self._write(sl, cover, col, self.layer + relief * cyl, rough)

    def blade(self, base, angle, length, width, profile, color0, color1, relief=0.012, rough=0.68,
              midrib=0.0, veins=None, edge=0.18, fold=0.12, mottling=0.12):
        """Leaf lamina along `angle` (radians, 0 = +U) from `base`.

        `profile(x)` gives the half width fraction for x in [0, 1]; `veins(x, y)` returns a
        0..1 vein mask in local coordinates (y in [-1, 1] across the half width).
        """
        self.layer += 1e-5
        ca, sa = cos(angle), sin(angle)
        tip = (base[0] + ca * length, base[1] + sa * length)
        pad = width + 1.5 / self.n
        win = self.window(min(base[0], tip[0]) - pad, min(base[1], tip[1]) - pad,
                          max(base[0], tip[0]) + pad, max(base[1], tip[1]) + pad)
        if win is None:
            return
        sl, uu, vv = win
        du, dv = uu - base[0], vv - base[1]
        x = (du * ca + dv * sa) / length
        y_abs = (-du * sa + dv * ca)
        half = profile(np.clip(x, 0.0, 1.0)) * width
        inside = (x >= 0.0) & (x <= 1.0)
        dist_edge = (half - np.abs(y_abs)) * self.n
        cover = np.where(inside, np.clip(dist_edge + 0.5, 0.0, 1.0), 0.0)
        if not (cover > 0).any():
            return
        y = y_abs / np.maximum(half, 1e-6)
        dome = np.sqrt(np.clip(1.0 - y * y, 0.0, 1.0))
        tone = np.clip(x, 0.0, 1.0)[..., None]
        col = np.asarray(color0, np.float32) * (1 - tone) + np.asarray(color1, np.float32) * tone
        light = 1.0 - fold * (y > 0) - edge * (1.0 - dome) ** 2
        relief_map = relief * dome
        if midrib > 0.0:
            rib = np.exp(-(y_abs * self.n / max(midrib * self.n, 0.6)) ** 2)
            light = light + 0.16 * rib
            relief_map = relief_map + relief * 0.8 * rib
        if veins is not None:
            vmask = veins(np.clip(x, 0.0, 1.0), np.clip(y, -1.0, 1.0))
            light = light + 0.10 * vmask
            relief_map = relief_map - relief * 0.35 * vmask
        mott = 1.0 + mottling * (self.grain[sl] - 0.5) * 2.0
        col = col * (light * mott)[..., None]
        self._write(sl, cover, np.clip(col, 0.0, 1.0), self.layer + relief_map, rough)

    def fan(self, base, angle, radius, spread, color0, color1, lobes=2, sinus=0.5, veins=26,
            relief=0.012, rough=0.66, crenate=0.04, rng=None):
        """Ginkgophyte fan lamina: wedge with radiating dichotomous veins and lobed margin."""
        self.layer += 1e-5
        pad = radius + 1.5 / self.n
        win = self.window(base[0] - pad, base[1] - pad, base[0] + pad, base[1] + pad)
        if win is None:
            return
        sl, uu, vv = win
        du, dv = uu - base[0], vv - base[1]
        r = np.hypot(du, dv)
        theta = np.arctan2(dv, du) - angle
        theta = (theta + pi) % (2 * pi) - pi
        half = spread * 0.5
        frac = theta / half
        margin = radius * (1.0 - 0.1 * frac ** 4) * (1.0 + crenate * np.sin(frac * 23.0 + angle * 7.0))
        for k in range(1, lobes):
            boundary = -1.0 + 2.0 * k / lobes
            depth = sinus * (1.0 if lobes == 2 else (0.75 if k % 2 else 0.45))
            margin = margin * (1.0 - depth * np.exp(-((frac - boundary) / 0.09) ** 2))
        wedge = np.clip((half - np.abs(theta)) * r * self.n + 0.5, 0.0, 1.0)
        cover = np.clip((margin - r) * self.n + 0.5, 0.0, 1.0) * wedge * (r > 0)
        if not (cover > 0).any():
            return
        rr = np.clip(r / radius, 0.0, 1.0)
        density = veins * (0.55 + 0.6 * rr)
        vein = np.abs(np.sin(frac * density * pi * 0.5)) ** 10
        tone = rr[..., None]
        col = np.asarray(color0, np.float32) * (1 - tone) + np.asarray(color1, np.float32) * tone
        dome = np.sin(np.clip(rr, 0, 1) * pi * 0.9 + 0.15)
        light = (0.84 + 0.12 * dome + 0.10 * vein) * (1.0 + 0.12 * (self.grain[sl] - 0.5) * 2.0)
        light = light - 0.10 * (np.abs(frac) > 0.85)
        col = col * light[..., None]
        relief_map = relief * (0.5 + 0.5 * dome) - relief * 0.3 * vein
        self._write(sl, cover, np.clip(col, 0.0, 1.0), self.layer + relief_map, rough)

    def disc(self, centre, rx, ry, angle, color, relief=0.02, rough=0.6, speckle=0.0):
        """Filled ellipse with a domed relief (cones, seeds, receptacles, sporangia)."""
        self.layer += 1e-5
        pad = max(rx, ry) + 1.5 / self.n
        win = self.window(centre[0] - pad, centre[1] - pad, centre[0] + pad, centre[1] + pad)
        if win is None:
            return
        sl, uu, vv = win
        ca, sa = cos(angle), sin(angle)
        du, dv = uu - centre[0], vv - centre[1]
        x = (du * ca + dv * sa) / rx
        y = (-du * sa + dv * ca) / ry
        d = np.sqrt(x * x + y * y)
        cover = np.clip((1.0 - d) * min(rx, ry) * self.n + 0.5, 0.0, 1.0)
        dome = np.sqrt(np.clip(1.0 - d * d, 0.0, 1.0))
        light = 0.72 + 0.34 * dome
        if speckle:
            light = light * (1.0 - speckle * (self.grain[sl] > 0.62))
        col = np.asarray(color, np.float32)[None, None, :] * light[..., None]
        self._write(sl, cover, np.clip(col, 0, 1), self.layer + relief * dome, rough)


def curve(base, angle, length, bend, count=12):
    """Points and tangent angles of a constant-curvature axis (bend = total turn, radians)."""
    pts, angles = [tuple(base)], [angle]
    step = length / count
    a = angle - bend * 0.5 / count
    x, y = base
    for i in range(count):
        a += bend / count
        x, y = x + cos(a) * step, y + sin(a) * step
        pts.append((x, y))
        angles.append(a)
    return pts, angles


def along(pts, angles, t):
    """Position and angle at fraction `t` of a polyline from `curve`."""
    f = min(max(t, 0.0), 1.0) * (len(pts) - 1)
    i = min(int(f), len(pts) - 2)
    k = f - i
    p = (pts[i][0] + (pts[i + 1][0] - pts[i][0]) * k, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * k)
    return p, angles[i] + (angles[i + 1] - angles[i]) * k


def heading(a, b):
    return atan2(b[1] - a[1], b[0] - a[0])
