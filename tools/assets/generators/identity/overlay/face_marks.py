"""Groomable and age marks of the face: brows, beard shadow, scalp hair, freckles and wrinkles.

Shapes live in the survivor head's source frame (`raster.Surface.face`: `X` toward the body's left, `H`
up, decimetres; the eyes sit at X = +-0.308, H = 7.284). Features mirror on |X| unless noted.
"""

import numpy as np

from .. import hairline
from . import draw

# Brow: from the medial head to the lateral tail along |X|, its centre height and half-widths.
BROW_X = (0.085, 0.56)
BROW_H = 7.475
BROWS = {
    "natural": {"peak": 0.62, "arch": 0.035, "width": (0.065, 0.026)},
    "soft_arch": {"peak": 0.52, "arch": 0.060, "width": (0.058, 0.027)},
    "straight": {"peak": 0.50, "arch": 0.008, "width": (0.060, 0.039)},
    "thick": {"peak": 0.60, "arch": 0.035, "width": (0.094, 0.044)},
    "thin": {"peak": 0.60, "arch": 0.045, "width": (0.033, 0.014)},
    "bushy": {"peak": 0.60, "arch": 0.030, "width": (0.088, 0.047), "rough": 0.55},
    "angled": {"peak": 0.68, "arch": 0.065, "width": (0.062, 0.026), "angled": True},
    "split": {"peak": 0.62, "arch": 0.035, "width": (0.065, 0.026), "gap": (0.50, 0.565)},
}
# Beard edges over |X|: the cheek line above, the neck line below.
CHEEK_LINE = ((0.0, 6.765), (0.18, 6.765), (0.30, 6.80), (0.42, 6.88), (0.55, 6.98), (0.70, 7.12), (0.76, 7.30))
NECK_LINE = ((0.0, 5.98), (0.30, 6.02), (0.50, 6.18), (0.65, 6.55), (0.72, 6.95), (0.76, 7.20))
JAW_CURVE = ((0.72, 7.15), (0.62, 6.70), (0.50, 6.40), (0.30, 6.22), (0.0, 6.16))
MOUTH = ((0.0, 6.595), (0.275, 0.102))
FRONT = 1.75
# Stubble strengths from here up grow as an even shadow; below, as sparse dots (light stubble).
HEAVY_STUBBLE = 0.75
# Under a geometry beard the stubble reaches past the beard's own region, thinning out: (distance in
# face-frame units, share of its density) per ring, out to about 5 mm. The beard grows out of shadowed skin
# instead of ending on bare skin.
HALO = ((0.032, 0.70), (0.065, 0.40))
PLAIN_STUBBLE = ("light_stubble", "heavy_stubble")
# The strength of the shadow under a geometry beard (`stubble_regions`), denser than heavy stubble.
UNDER_BEARD = 1.0


def _frame(surface):
    x, h, d = (surface.face[..., k] for k in range(3))
    front = surface.head & (np.abs(surface.theta) < FRONT)
    return np.abs(x), x, h, d, front


def _brow_shape(ax, h, style):
    spec = BROWS[style]
    t = (ax - BROW_X[0]) / (BROW_X[1] - BROW_X[0])
    peak, arch = spec["peak"], spec["arch"]
    if spec.get("angled"):
        rise = np.where(t < peak, t / peak, 1 - (t - peak) / (1 - peak) * 1.5)
        lift = arch * np.clip(rise, -0.6, 1)
    else:
        lift = arch * np.exp(-((t - peak) / 0.40) ** 2)
    centre = BROW_H + lift - 0.035 * draw.smooth(0.72, 1.05, t) + 0.006 * (1 - t)
    w0, w1 = spec["width"]
    half = (w0 + (w1 - w0) * np.clip(t, 0, 1) ** 0.85) * (1 - 0.55 * draw.smooth(0.85, 1.08, t))
    rough = spec.get("rough", 0.18)
    edge = half * (1 + rough * (draw.noise(ax, h, 0.03, 7) - 0.5))
    band = 1 - draw.smooth(edge * 0.65, edge * 1.12, np.abs(h - centre))
    ends = draw.smooth(-0.05, 0.05, t) * (1 - draw.smooth(0.98, 1.10, t))
    if "gap" in spec:
        g0, g1 = spec["gap"]
        ends = ends * (1 - draw.smooth(g0 - 0.02, g0, t) * (1 - draw.smooth(g1, g1 + 0.02, t)))
    return band * ends, t


def brow(surface, style):
    ax, x, h, d, front = _frame(surface)
    shape, t = _brow_shape(ax, h, style)
    # Hairs rise steeply at the medial head and sweep outward along the tail. Skin shows between them, and
    # the medial head is sparser than the body (a solid band read as paint).
    angle = np.radians(78 - 63 * draw.smooth(0.0, 0.45, t))
    hairs = draw.streaks(ax, h, angle, 0.05, 0.0045, seed=3)
    start = 0.55 + 0.45 * draw.smooth(0.0, 0.22, t)
    value = shape * start * (0.42 + 0.58 * hairs)
    if style == "bushy":
        strays = draw.dots(ax, h, 0.018, 0.005, 0.5, seed=19) * (shape > 0.02) * (shape < 0.6)
        value = np.maximum(value, strays * 0.7)
    return np.clip(value, 0, 1) * front * (d > 0.4)


def _line(knots, ax):
    xs, hs = zip(*knots)
    return np.interp(ax, xs, hs)


def _not_mouth(x, h, grow=0.0):
    (cx, ch), (rx, ry) = MOUTH
    return 1 - draw.ellipse(x, h, (cx, ch), (rx + grow, ry + grow), soft=0.12)


def beard_area(surface, lift=0.0, neck=0.0):
    """The full beard: cheeks below the cheek line, the lip, chin and under the jaw to the neck line."""
    ax, x, h, d, front = _frame(surface)
    top = _line(CHEEK_LINE, ax) - lift
    bottom = _line(NECK_LINE, ax) + neck
    area = draw.smooth(-0.025, 0.015, top - h) * draw.smooth(-0.02, 0.02, h - bottom)
    area *= (1 - draw.smooth(0.74, 0.78, ax)) * _not_mouth(x, h)
    return area * front


def mustache(surface):
    ax, x, h, d, front = _frame(surface)
    lip = draw.smooth(6.665, 6.69, h) * (1 - draw.smooth(6.765, 6.79, h)) * (1 - draw.smooth(0.27, 0.31, ax))
    corners = draw.polyline(ax, h, ((0.24, 6.70), (0.29, 6.62), (0.30, 6.54)), 0.028, taper=(1.0, 0.5))
    return np.maximum(lip, corners) * _not_mouth(x, h) * front * (d > 0.6)


def chin(surface, half_width=0.22, top=6.47):
    ax, x, h, d, front = _frame(surface)
    area = (1 - draw.smooth(half_width - 0.03, half_width, ax)) * (1 - draw.smooth(top - 0.02, top, h))
    area *= draw.smooth(6.08, 6.14, h) * _not_mouth(x, h, 0.005)
    soul = draw.ellipse(x, h, (0.0, 6.465), (0.045, 0.03))
    return np.maximum(area, soul) * front


def chin_strap(surface):
    ax, x, h, d, front = _frame(surface)
    return draw.polyline(ax, h, JAW_CURVE, 0.065, taper=(0.8, 1.0)) * front


def sideburns(surface):
    """A strip in front of the ear from the ear lobe up to the ear's top, where the hairline's own sideburn
    on the scalp takes over: widest there, its front edge drawing back toward the ear lower down until it
    ends in a narrow point (a plate of even width up the temple read as pasted on)."""
    ax, x, h, d, front = _frame(surface)
    lower = np.clip((7.30 - h) / 0.42, 0, 1)
    inner = 0.62 + 0.08 * lower ** 1.5
    area = draw.smooth(inner, inner + 0.04, ax) * (1 - draw.smooth(0.74, 0.77, ax))
    return area * draw.smooth(6.86, 6.94, h) * (1 - draw.smooth(7.24, 7.34, h)) * front


def beard_regions(surface):
    """The shadow region of every beard style that has one."""
    full = beard_area(surface)
    tache = mustache(surface)
    goatee = np.maximum.reduce((tache, chin(surface, 0.24),
                                draw.polyline(np.abs(surface.face[..., 0]), surface.face[..., 1],
                                              ((0.27, 6.62), (0.25, 6.46)), 0.03) * _frame(surface)[4]))
    return {
        "light_stubble": (full, 0.42), "heavy_stubble": (full, 0.92),
        "short_boxed": (beard_area(surface, lift=0.03, neck=0.10), 0.80), "full": (full, 0.85),
        "long": (full, 0.85), "braided": (full, 0.85), "goatee": (goatee, 0.80), "mustache": (tache, 0.80),
        "mustache_chin": (np.maximum(tache, chin(surface, 0.15, 6.44)), 0.80),
        "chin_strap": (chin_strap(surface), 0.80), "sideburns": (sideburns(surface), 0.80),
    }


class _Patch:
    """The texels `where` of `surface` with their face frame moved by (`dx`, `dh`): a region evaluated on it
    moves the other way. Only the front of the head, so the halo's many passes stay cheap."""

    def __init__(self, surface, where, dx, dh):
        self.face = surface.face[where] + np.array((dx, dh, 0.0))
        self.head, self.theta, self.point = surface.head[where], surface.theta[where], surface.point[where]


def stubble_regions(surface):
    """(region, strength) of every stubble layer: the plain stubbles' own, and each geometry beard's region
    with a fainter halo past it (the region moved round `HALO`'s rings), kept off the lips."""
    regions = beard_regions(surface)
    _, x, h, _, front = _frame(surface)
    where = np.nonzero(front)
    halo = {}
    for distance, share in HALO:
        for k in range(8):
            angle = (k + distance / HALO[-1][0] * 0.5) * np.pi / 4
            moved = beard_regions(_Patch(surface, where, distance * np.cos(angle), distance * np.sin(angle)))
            for style, (region, _) in moved.items():
                halo[style] = np.maximum(halo.get(style, 0.0), share * region)
    keep = _not_mouth(x, h, 0.01)[where]
    out = {}
    for style, (region, strength) in regions.items():
        if style not in PLAIN_STUBBLE:
            region = region.copy()
            region[where] = np.maximum(region[where], halo[style] * keep)
            strength = UNDER_BEARD
        out[style] = (region, strength)
    return out


def stubble(surface, region, strength):
    """Beard shadow: light stubble is sparse follicle dots over clear skin, heavy stubble (and the shadow under
    every geometry beard) an even growth where the dots barely show. Either feathers out irregularly at its
    border instead of stopping on the region's line."""
    ax, x, h, d, front = _frame(surface)
    heavy = strength >= HEAVY_STUBBLE
    follicles = draw.dots(x, h, 0.011, 0.0055, 0.95 if heavy else 0.70, seed=41)
    grain = draw.noise(x, h, 0.04, 43)
    feather = np.clip(region * (0.78 + 0.44 * draw.fbm(x, h, 0.06, 47)), 0, 1)
    if strength >= UNDER_BEARD:
        # Under a geometry beard: the dense growth its fur layers rise from, so no bare skin shows between
        # their hairs.
        base, share = (0.74, 0.20)
    else:
        base, share = (0.50, 0.40) if heavy else (0.10, 0.78)
    return np.clip(feather * min(strength, 1.0) * (base + share * follicles + 0.10 * grain), 0, 1)


def scalp(surface, kind):
    """Short hair painted on the scalp: alone for the shaved and buzzed styles, and under every geometry style,
    where it runs a little below the module's edge so the hair seems to grow out of the skin."""
    point = surface.point
    z = point[..., 2]
    softness = {"shaved": 0.004, "buzz": 0.0025, "hairline": 0.006}[kind]
    region = hairline.weight(surface.theta, z, softness) * surface.head
    x, h = surface.face[..., 0], surface.face[..., 1]
    if kind == "shaved":
        return region * 0.32 * (0.45 + 0.55 * draw.dots(x, h, 0.012, 0.005, 0.9, seed=51))
    # The head's angle times its ~0.9 dm radius is arc length in the face frame.
    growth = draw.fbm(surface.theta * 0.9, h, 0.05, 53)
    if kind == "buzz":
        return region * (0.72 + 0.28 * growth)
    # Under a module: full where the module covers it, a stippled growth where its edge thins out.
    follicles = draw.dots(x, h, 0.010, 0.0045, 0.95, seed=57)
    return region * (0.72 * region + (1 - region) * (0.35 + 0.45 * follicles + 0.2 * growth))


def freckles(surface):
    ax, x, h, d, front = _frame(surface)
    cheeks = draw.ellipse(ax, h, (0.33, 7.06), (0.24, 0.16), soft=0.8)
    nose = draw.ellipse(x, h, (0.0, 7.08), (0.16, 0.14), soft=0.8)
    brow = draw.ellipse(x, h, (0.0, 7.75), (0.42, 0.18), soft=0.9) * 0.35
    density = np.clip(np.maximum.reduce((cheeks, nose, brow)), 0, 1) * front * (d > 0.3)
    face = draw.dots(x, h, 0.030, 0.015, density, seed=61) * (0.65 + 0.35 * draw.noise(x, h, 0.2, 62))
    body = _body_freckles(surface)
    return np.clip(np.where(surface.head, face, body), 0, 1)


def _body_freckles(surface):
    """Sun freckles over the shoulders, upper back and outer arms (reference metres)."""
    x, y, z = (surface.point[..., k] for k in range(3))
    shoulders = draw.smooth(1.30, 1.42, z) * (1 - draw.smooth(1.47, 1.50, z))
    arms = draw.smooth(0.18, 0.24, np.abs(x)) * draw.smooth(1.0, 1.25, z) * 0.6
    density = np.maximum(shoulders, arms) * 0.7
    return draw.dots(x + 0.31 * y, z + 0.17 * y, 0.009, 0.0032, density, seed=67) * \
        (0.45 + 0.55 * draw.noise(x, z, 0.06, 68))


def wrinkles(surface):
    ax, x, h, d, front = _frame(surface)
    wobble = 0.012 * (draw.noise(x, h, 0.18, 71) - 0.5)
    lines = []
    for row, (height, span) in enumerate(((7.70, 0.42), (7.80, 0.46), (7.91, 0.40), (8.01, 0.30))):
        y = h + wobble + 0.03 * np.cos(x * 3.1 + row)
        lines.append(draw.polyline(x, y, ((-span, height), (span, height)), 0.010, taper=(0.3, 0.3)) * 0.8)
    lines.append(draw.polyline(ax, h, ((0.055, 7.44), (0.045, 7.58)), 0.008, taper=(0.4, 0.8)))
    for angle in (-0.35, 0.0, 0.38):
        start = (0.475, 7.29)
        end = (0.475 + 0.15 * np.cos(angle), 7.29 + 0.15 * np.sin(angle))
        lines.append(draw.polyline(ax, h, (start, end), 0.008, taper=(1.0, 0.2)) * 0.85)
    lines.append(draw.polyline(ax, h, ((0.17, 6.86), (0.24, 6.72), (0.30, 6.57)), 0.014, taper=(0.6, 0.9)))
    lines.append(draw.polyline(ax, h, ((0.30, 6.53), (0.31, 6.42), (0.33, 6.34)), 0.010, taper=(1.0, 0.3)) * 0.7)
    lines.append(draw.polyline(ax, h, ((0.18, 7.17), (0.31, 7.12), (0.44, 7.17)), 0.009, taper=(0.3, 0.6)) * 0.7)
    face = np.maximum.reduce(lines) * front * (d > 0.3)
    # Two faint creases around the front of the neck, bowing down at the throat.
    creases = [draw.polyline(ax, h - 0.06 * np.cos(x * 2.4) + 0.012 * draw.noise(x, h, 0.2, 73 + k),
                             ((0.0, height), (span, height)), 0.007, taper=(1.0, 0.15)) * strength
               for k, (height, span, strength) in enumerate(((6.20, 0.42, 0.45), (6.36, 0.36, 0.35)))]
    neck = np.maximum.reduce(creases) * front
    return np.clip(np.maximum(face, neck), 0, 1)
