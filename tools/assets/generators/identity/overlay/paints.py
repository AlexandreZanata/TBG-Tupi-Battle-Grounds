"""Face paint patterns: original Origins motifs (river lines, claws, ferns, stars, dew, ash and mud).

None reproduces a real people's sacred or identifying design (ART-016-I05): the shapes are drawn from the
game's own world (raptor claws, fern fronds, river courses, the crossing stars) and kept simple and
asymmetric where a real tradition would be symmetric and codified. Coordinates are the face frame
(`raster.Surface.face`), +X toward the body's left.
"""

import numpy as np

from . import draw


def _rough(x, h, seed):
    """Hand-applied pigment: slightly uneven density and a dry-brush edge."""
    return 0.78 + 0.22 * draw.fbm(x, h, 0.05, seed)


def river_line(x, h):
    path = ((0.08, 7.98), (0.22, 7.80), (0.34, 7.62), (0.42, 7.38), (0.44, 7.10), (0.40, 6.86), (0.47, 6.60),
            (0.52, 6.40))
    return draw.polyline(x + 0.012 * np.sin(h * 11), h, path, 0.028, taper=(0.5, 0.9))


def claw_mark(x, h):
    return np.maximum.reduce([draw.polyline(x, h, ((0.62 - k * 0.02, 7.26 - k * 0.09), (0.27 - k * 0.02, 6.86 - k * 0.09)),
                                            0.030, taper=(0.3, 1.0)) for k in (0, 1, 2)])


def hunter_band(x, h):
    band = draw.smooth(7.17, 7.21, h + 0.02 * x ** 2) * (1 - draw.smooth(7.39, 7.43, h - 0.03 * x ** 2))
    return band * (1 - draw.smooth(0.70, 0.76, np.abs(x)))


def dew_dots(x, h):
    centres = [(s * cx, ch) for s in (-1, 1) for cx, ch in ((0.22, 7.06), (0.33, 7.02), (0.44, 7.05))]
    centres += [(0.0, 7.72), (0.0, 7.60)]
    return np.maximum.reduce([draw.ellipse(x, h, c, (0.03, 0.03), soft=0.25) for c in centres])


def scale_brow(x, h):
    marks = []
    for row, base in enumerate((7.64, 7.72)):
        for cx in np.arange(-0.48 + 0.04 * row, 0.50, 0.08):
            ring = draw.ellipse(x, h, (cx, base), (0.042, 0.042), soft=0.15)
            inner = draw.ellipse(x, h, (cx, base + 0.012), (0.030, 0.030), soft=0.15)
            marks.append(ring * (1 - inner) * (h > base - 0.005))
    return np.maximum.reduce(marks)


def half_face(x, h):
    edge = 0.015 * np.sin(h * 23) + 0.01 * (draw.noise(x, h, 0.04, 101) - 0.5)
    return draw.smooth(0.0, 0.03, x + edge) * draw.smooth(6.15, 6.25, h) * (1 - draw.smooth(7.95, 8.05, h))


def chin_bars(x, h):
    return np.maximum.reduce([draw.polyline(x, h, ((cx, 6.46), (cx * 1.1, 6.20)), 0.022, taper=(1.0, 0.7))
                              for cx in (-0.10, 0.0, 0.10)])


def wing_temples(x, h):
    ax = np.abs(x)
    feathers = [draw.polyline(ax, h, ((0.47, 7.31), (0.60 + 0.03 * k, 7.42 + 0.09 * k), (0.70 + 0.02 * k, 7.50 + 0.12 * k)),
                              0.024, taper=(1.0, 0.15)) for k in (0, 1, 2)]
    return np.maximum.reduce(feathers)


def fern_frond(x, h):
    stem = ((0.44, 6.42), (0.53, 6.72), (0.58, 7.02), (0.59, 7.30), (0.56, 7.52))
    parts = [draw.polyline(x, h, stem, 0.012, taper=(1.0, 0.4))]
    for t in np.linspace(0.08, 0.9, 8):
        index = min(int(t * (len(stem) - 1)), len(stem) - 2)
        local = t * (len(stem) - 1) - index
        (x0, h0), (x1, h1) = stem[index], stem[index + 1]
        cx, ch = x0 + (x1 - x0) * local, h0 + (h1 - h0) * local
        size = 0.10 * (1.1 - t)
        for side in (-1, 1):
            tip = (cx + side * size * 0.9, ch + size * 0.5)
            parts.append(draw.polyline(x, h, ((cx, ch), tip), 0.018 * (1.1 - t), taper=(1.0, 0.2)))
    return np.maximum.reduce(parts)


def ash_smudge(x, h):
    shape = draw.ellipse(x, h, (0.05, 7.58), (0.42, 0.26), soft=0.9)
    cloud = draw.fbm(x, h, 0.12, 111)
    return draw.smooth(0.38, 0.62, shape * (0.5 + 0.7 * cloud)) * 0.85


def mud_stripes(x, h):
    ax = np.abs(x)
    rough = 0.015 * (draw.noise(x, h, 0.05, 121) - 0.5)
    stripes = [draw.polyline(ax, h + rough, ((0.24, ch), (0.60, ch + 0.05)), 0.026, taper=(0.6, 1.0))
               for ch in (6.93, 7.06)]
    return np.maximum.reduce(stripes)


def raptor_eyes(x, h):
    ax = np.abs(x)
    ring = draw.ellipse(ax, h, (0.31, 7.285), (0.205, 0.125), soft=0.1)
    hole = draw.ellipse(ax, h, (0.31, 7.285), (0.165, 0.090), soft=0.1)
    tail = draw.polyline(ax, h, ((0.48, 7.30), (0.62, 7.36), (0.74, 7.40)), 0.035, taper=(1.0, 0.1))
    return np.maximum(ring * (1 - hole), tail)


def _star(x, h, centre, size):
    dx, dh = x - centre[0], h - centre[1]
    angle = np.arctan2(dh, dx)
    radius = size * (0.42 + 0.58 * np.abs(np.cos(2 * angle)) ** 4)
    return 1 - draw.smooth(radius * 0.8, radius * 1.1, np.hypot(dx, dh))


def star_trail(x, h):
    stars = [((-0.62 + 0.16 * k, 7.56 + 0.07 * k - 0.012 * k * k), 0.065 - 0.008 * k) for k in range(6)]
    trail = draw.polyline(x, h, [c for c, _ in stars], 0.006) * 0.8
    return np.maximum(np.maximum.reduce([_star(x, h, c, s) for c, s in stars]), trail)


def crescent_brow(x, h):
    ax = np.abs(x)
    outer = draw.ellipse(ax, h, (0.31, 7.57), (0.22, 0.085), soft=0.1)
    inner = draw.ellipse(ax, h, (0.31, 7.535), (0.20, 0.075), soft=0.1)
    return outer * (1 - inner) * draw.smooth(7.54, 7.56, h)


PATTERNS = {name: function for name, function in (
    ("river_line", river_line), ("claw_mark", claw_mark), ("hunter_band", hunter_band), ("dew_dots", dew_dots),
    ("scale_brow", scale_brow), ("half_face", half_face), ("chin_bars", chin_bars),
    ("wing_temples", wing_temples), ("fern_frond", fern_frond), ("ash_smudge", ash_smudge),
    ("mud_stripes", mud_stripes), ("raptor_eyes", raptor_eyes), ("star_trail", star_trail),
    ("crescent_brow", crescent_brow))}


def paint(surface, pattern):
    x, h, d = (surface.face[..., k] for k in range(3))
    front = surface.head & (np.abs(surface.theta) < 1.8) & (d > 0.0)
    # Paint stays off the lips' inner edge and the eyes' wet line: those keep the skin.
    lids = 1 - draw.ellipse(np.abs(x), h, (0.31, 7.285), (0.15, 0.06), soft=0.3)
    value = PATTERNS[pattern](x, h) * _rough(x, h, sum(map(ord, pattern)) % 997)
    return np.clip(value, 0, 1) * front * lids
