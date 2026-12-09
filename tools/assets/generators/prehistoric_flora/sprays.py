"""Painted shoot systems for shrub atlases: forking twigs with a callback at every node.

`twig` draws a tapering, optionally zig-zag shoot and calls `node(c, rng, p, a, t, side,
depth)` at each node so a species can hang leaves, thorns, cones or catkins there;
laterals fork recursively. `fascicle` paints the broom of jointed green stems of a
joint-fir. Coordinates are UV units, as in `canvas`.
"""

from math import cos, pi, sin

from . import canvas as cv
from . import fronds as fr


def twig(c, rng, base, angle, length, width, color, depth=0, max_depth=2, nodes=6, node=None, zigzag=0.0,
         branching=0.55, spread=(0.45, 0.85), bend=0.3):
    pts = [tuple(base)]
    angles = [angle]
    a = angle
    step = length / nodes
    x, y = base
    for i in range(nodes):
        kink = zigzag * (1 if i % 2 else -1)
        a_seg = a + kink + rng.uniform(-bend, bend) / nodes
        x, y = x + cos(a_seg) * step, y + sin(a_seg) * step
        pts.append((x, y))
        angles.append(a_seg)
        a = a + rng.uniform(-bend, bend) / nodes
    for i, (p0, p1) in enumerate(zip(pts, pts[1:])):
        f0, f1 = i / nodes, (i + 1) / nodes
        c.stroke(p0, p1, width * (1 - 0.65 * f0), width * (1 - 0.65 * f1), color, relief=0.01, shade=0.4, rough=0.8)
    for i in range(1, nodes + 1):
        t = i / nodes
        side = 1 if i % 2 else -1
        if node is not None:
            node(c, rng, pts[i], angles[i], t, side, depth)
        if depth < max_depth and i < nodes - 1 and rng.random() < branching:
            twig(c, rng, pts[i], angles[i] + side * rng.uniform(*spread), length * rng.uniform(0.38, 0.55) * (1 - 0.4 * t),
                 width * 0.62, color, depth + 1, max_depth, max(3, nodes - 2), node, zigzag, branching * 0.8, spread,
                 bend)
    return pts


def fascicle(c, rng, base, angle, length, width, colors, count=12, spread=0.55, joints=7, cone=None):
    """A broom of slender jointed photosynthetic stems (joint-fir): dark nodes with scale leaves."""
    col0, col1 = colors
    for k in range(count):
        f = (k + rng.uniform(-0.4, 0.4)) / max(count - 1, 1) - 0.5
        ln = length * rng.uniform(0.7, 1.0) * (1 - 0.25 * abs(f))
        a = angle - f * spread + rng.uniform(-0.05, 0.05)
        pts, angles = cv.curve((base[0] + f * width * 6, base[1]), a, ln, rng.uniform(-0.15, 0.15), count=joints)
        tone = rng.uniform(0.85, 1.15)
        for i, (p0, p1) in enumerate(zip(pts, pts[1:])):
            col = fr.shade(fr.mix(col0, col1, i / joints), tone)
            c.stroke(p0, p1, width * (1 - 0.35 * i / joints), width * (1 - 0.35 * (i + 1) / joints), col,
                     relief=0.009, shade=0.45, rough=0.62)
        for i, p in enumerate(pts[1:-1], 1):
            a_i = angles[i]
            nx, ny = -sin(a_i), cos(a_i)
            for side in (-1, 1):
                c.blade((p[0] + nx * side * width * 0.5, p[1] + ny * side * width * 0.5), a_i + side * 0.5,
                        width * 2.2, width * 0.5, fr.lanceolate(0.5), (0.28, 0.22, 0.14), (0.42, 0.36, 0.22),
                        relief=0.006, rough=0.8)
            if cone is not None and rng.random() < cone:
                c.disc((p[0] + nx * width * 1.6, p[1] + ny * width * 1.6), width * 1.25, width * 1.6, a_i,
                       (0.72, 0.22, 0.10), relief=0.02, rough=0.4)
                c.disc((p[0] - nx * width * 1.6, p[1] - ny * width * 1.6), width * 1.2, width * 1.5, a_i,
                       (0.66, 0.18, 0.08), relief=0.02, rough=0.4)
