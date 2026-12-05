"""Hair strands rasterised into float canvases: anti-aliased tapering polylines that wrap at the canvas
edges, so a texture made of them tiles without a seam. Canvases are bottom-up (row 0 is v = 0)."""

import numpy as np

COVER = "cover"
RAMP = "ramp"


def _segment(alpha, value, a, b, widths, peak, shades, profile, wrap_y):
    """One straight piece of a strand from `a` to `b` (pixels), its width and shade running between ends."""
    height, width = alpha.shape
    reach = max(widths) / 2 + 1.5
    xs = np.arange(int(np.floor(min(a[0], b[0]) - reach)), int(np.ceil(max(a[0], b[0]) + reach)) + 1)
    ys = np.arange(int(np.floor(min(a[1], b[1]) - reach)), int(np.ceil(max(a[1], b[1]) + reach)) + 1)
    if not wrap_y:
        ys = ys[(ys >= 0) & (ys < height)]
    if not len(xs) or not len(ys):
        return
    gx, gy = np.meshgrid(xs + 0.5, ys + 0.5)
    dx, dy = b[0] - a[0], b[1] - a[1]
    t = np.clip(((gx - a[0]) * dx + (gy - a[1]) * dy) / max(dx * dx + dy * dy, 1e-9), 0.0, 1.0)
    dist = np.hypot(gx - (a[0] + t * dx), gy - (a[1] + t * dy))
    half = (widths[0] + (widths[1] - widths[0]) * t) / 2
    if profile == COVER:
        # Pixel coverage of a strand edge: hairs under a pixel wide fade instead of vanishing.
        cover = np.clip(half - dist + 0.5, 0.0, 1.0) * np.clip(half * 2, 0.0, 1.0)
    else:
        # Strongest on the strand's axis: an alpha cutoff keeps a thinner core the higher it is set.
        cover = np.clip(1.0 - dist / np.maximum(half, 0.5), 0.0, 1.0)
    strand = cover * peak
    shade = shades[0] + (shades[1] - shades[0]) * t
    rows, cols = np.ix_(ys % height, xs % width)
    old_alpha = alpha[rows, cols]
    over = strand > old_alpha
    value[rows, cols] = np.where(over, shade, value[rows, cols])
    alpha[rows, cols] = np.maximum(old_alpha, strand)


def stroke(alpha, value, points, widths, peak, shades, profile=COVER, wrap_y=True):
    """Draw a strand along `points` (x, y pixels) with a width and a shade per point. Where it is stronger
    than what is drawn already, it takes over the shade: later, stronger hairs lie on top."""
    for k in range(len(points) - 1):
        _segment(alpha, value, points[k], points[k + 1], (widths[k], widths[k + 1]), peak,
                 (shades[k], shades[k + 1]), profile, wrap_y)


def path(root, direction, length, bend, steps):
    """`steps` + 1 points of a strand from `root`, `length` pixels along `direction` (radians from +x),
    turning by `bend` radians in all."""
    points = [np.array(root, dtype=float)]
    for k in range(steps):
        angle = direction + bend * (k + 0.5) / steps
        points.append(points[-1] + length / steps * np.array((np.cos(angle), np.sin(angle))))
    return points
