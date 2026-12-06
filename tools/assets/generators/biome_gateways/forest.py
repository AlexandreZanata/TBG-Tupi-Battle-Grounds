"""Outer-forest gateway: weathered ashlar pylons engulfed by strangler figs, moss, vines and ferns.

The figs grew on the ruin after the passage fell silent: a tall broken trunk crowns
the left pylon and a squat one the right, whose flying root arcs out and down the
outer side. Their roots pour over the caps, wrap the pylons and land as buttress
flanges. Everything grows outside the road and the veil, and no root crosses a jewel.
The glyph friezes, bronze clamps, energy vein, jewel seats and destination plaque are
the shared ancestral language.
"""

import math

from . import kit

GRAIN = ("growth", "plank")
TOPS = {-1: 5.55, 1: 5.05}


def courses(zs, top):
    """(z0, z1, width, depth, surface) of the stacked pylon, from the sunken plinth up to the cap."""
    return [
        (-0.10, 0.42, 2.25, 2.05, "stone"),
        (0.42, 1.18, 1.84, 1.40, "stone"),
        (1.18, 1.52, 1.96, 1.52, "glyph"),
        (1.52, zs - 0.55, 1.74, 1.30, "stone"),
        (zs - 0.55, zs + 0.55, 1.70, 1.24, "stone"),
        (zs + 0.55, zs + 0.82, 1.80, 1.36, "glyph"),
        (zs + 0.82, top - 0.48, 1.62, 1.18, "stone"),
        (top - 0.48, top, 1.86, 1.45, "stone"),
    ]


def half(stack, z):
    for z0, z1, w, d, _ in stack:
        if z <= z1:
            return w / 2, d / 2
    return stack[-1][2] / 2, stack[-1][3] / 2


def face(stack, z, phi):
    """Distance from the pylon axis to its rounded-box surface along local angle phi."""
    hx, hy = half(stack, max(z, -0.05))
    c, s = abs(math.cos(phi)), abs(math.sin(phi))
    return 1 / ((c / hx) ** 4 + (s / hy) ** 4) ** 0.25


def at(s, cx, r, phi, z):
    return (cx + s * r * math.cos(phi), r * math.sin(phi), z)


def pylon(m, s, cx, zs):
    top = TOPS[s]
    stack = courses(zs, top)
    plan = stack
    if m.lod == 2:
        plan = [stack[0], stack[1], stack[2], stack[3], stack[4], stack[5], (zs + 0.82, top, 1.70, 1.30, "stone")]
    elif m.lod >= 3:
        plan = [(-0.10, zs - 0.55, 2.0, 1.6, "stone"), stack[4], (zs + 0.55, top, 1.75, 1.35, "stone")]
    for k, (z0, z1, w, d, surface) in enumerate(plan):
        last = k == len(plan) - 1
        spin = s * (0.06 if last else (0 if k == 0 else m.rng.uniform(-0.03, 0.03)))
        drift = 0.08 if last else (0.0 if k == 0 else m.rng.uniform(0.0, 0.04))
        y = m.rng.uniform(-0.03, 0.03)
        if surface == "stone" and m.lod <= 1 and 0 < k and not last:
            # Ashlar joints: two blocks per course, split away from the jewel.
            cut = m.rng.uniform(0.15, 0.35) * (1 if k % 2 else -1)
            for lo, hi in ((-w / 2, cut - 0.012), (cut + 0.012, w / 2)):
                m.block("Weathered ashlar", (cx + s * (drift + (lo + hi) / 2), y, (z0 + z1) / 2),
                        (hi - lo, d, z1 - z0), surface, 0.12, spin + m.rng.uniform(-0.015, 0.015))
        else:
            m.block("Weathered pylon course", (cx + s * drift, y, (z0 + z1) / 2), (w, d, z1 - z0), surface,
                    0.12 if surface == "stone" else 0.07, spin)
    if m.lod <= 1:
        for z, w, d in ((0.44, 2.17, 1.97), (1.54, 1.90, 1.46), (top + 0.02, 1.62, 1.22)):
            m.block("Moss cushion", (cx + s * 0.03, 0.02, z), (w, d, 0.07 if z < top else 0.12), "moss", 0.2,
                    s * 0.05)
    kit.clamps(m, cx + s * 0.04, 0.0, [top - 0.62, 1.10], 1.70, 1.28, s * 0.03)
    kit.crystal(m, cx, zs, -0.62)
    kit.vein(m, [(cx + s * 0.50, -0.715, 0.50), (cx + s * 0.50, -0.715, 1.08), (cx + s * 0.50, -0.785, 1.34),
                 (cx + s * 0.47, -0.665, 1.70), (cx + s * 0.40, -0.645, zs - 0.80), (cx + s * 0.18, -0.64, zs - 0.62)])
    return stack, top


def root(m, s, cx, stack, keys, r_top, r_low, foot=None, embed=0.5):
    """A root through (phi, z) keys hugging the pylon, then an optional foot (phi, reach) to the ground.

    The foot is carried by a buttress flange whose top edge follows the root.
    """
    samples = m.pick(14, 9, 5, 3)
    path = kit.spline(keys, samples)
    pts, radii = [], []
    cap = stack[-1][1]
    for j, (phi, z) in enumerate(path):
        r = r_top + (r_low - r_top) * j / samples
        rad = face(stack, z, phi) + r * (1 - embed) if z < cap - 0.02 else face(stack, z, phi) * 0.55
        pts.append(at(s, cx, rad, phi, z))
        radii.append(r)
    if foot:
        phi_f, reach = foot
        phi0, z0 = keys[-1]
        start = face(stack, z0, phi0) + r_low * 0.3
        tops = []
        for t in m.pick((0.3, 0.6, 0.85, 1.0), (0.4, 0.75, 1.0), (0.5, 1.0), (1.0,)):
            phi = phi0 + (phi_f - phi0) * min(1, t * 1.6)
            rad = start + (reach - start) * t
            z = z0 * (1 - t) ** 1.5 + 0.02
            pts.append(at(s, cx, rad, phi, z))
            radii.append(max(r_low * (1 - 0.8 * t), 0.03))
            tops.append(at(s, cx, rad, phi, z + radii[-1] * 0.2))
        if m.lod <= 2 and len(tops) > 1:
            wall = [at(s, cx, face(stack, z0 * 0.8, phi0) * 0.8, phi0, z0 * 0.92)] + tops[:-1]
            kit.flange(m, "Buttress flange", wall, r_low * 1.1, r_low * 3.2, "growth")
    kit.loft(m, "Strangler fig root", pts, radii, "growth", m.pick(8, 6, 5, 4), wobble=0.05 if m.lod == 0 else 0)


def roots(m, s, cx, stack, top):
    """Hand-placed root keys per pylon: (phi, z) along the faces, avoiding each jewel window."""
    zs = 3.24 if s < 0 else 2.78
    t = top + 0.25
    left = [
        # Major roots carry buttress feet; minor ones fill the faces. phi 0 points away from the road.
        ([(-0.70, t), (-0.62, top - 0.6), (-0.30, zs + 0.5), (-0.38, zs - 0.6), (-0.80, 1.55)], 0.40, 0.29,
         (-0.85, 2.35)),
        ([(0.35, t), (0.20, top - 0.8), (0.40, zs), (0.85, 2.1), (0.95, 1.75)], 0.40, 0.30, (0.55, 2.55)),
        ([(1.75, t), (1.95, top - 0.9), (2.30, zs - 0.2), (2.45, 1.75)], 0.32, 0.24, (1.85, 1.75)),
        ([(-1.35, t), (-1.85, zs + 1.15), (-2.30, zs + 0.6), (-2.40, zs - 0.8), (-2.35, 1.35)], 0.22, 0.17,
         (-1.80, 1.55)),
        ([(-0.55, 2.0), (-1.20, 1.88), (-1.80, 1.75), (-2.25, 1.62)], 0.14, 0.11, None),
        ([(0.0, top - 0.3), (0.10, zs + 0.8), (-0.05, zs - 0.4), (0.15, 0.9)], 0.15, 0.12, (0.05, 1.65)),
    ]
    right = [
        ([(-0.72, t), (-0.55, top - 0.7), (-0.30, zs + 0.5), (-0.42, zs - 0.7), (-0.85, 1.45)], 0.38, 0.28,
         (-0.80, 2.30)),
        ([(0.60, t), (0.85, zs + 0.6), (1.15, zs - 0.6), (1.30, 1.5)], 0.38, 0.28, (1.05, 2.05)),
        ([(2.10, t), (2.25, zs + 0.3), (2.40, 1.6)], 0.28, 0.21, (1.90, 1.70)),
        ([(-1.60, t), (-2.05, zs + 1.0), (-2.35, zs - 0.4), (-2.30, 1.30)], 0.20, 0.15, (-1.75, 1.45)),
        ([(0.10, top - 0.4), (-0.10, zs), (0.10, 1.2), (0.05, 0.75)], 0.16, 0.12, (0.20, 1.55)),
    ]
    for spec in (left if s < 0 else right)[: m.pick(6, 5, 4, 2)]:
        root(m, s, cx, stack, *spec)


def crown(m, s, cx, top):
    n = m.pick(11, 8, 6, 5)
    if s < 0:
        # A tall broken fig trunk with a snapped limb: the forest gate's far silhouette.
        levels = ((top - 0.25, 0.78), (top + 0.35, 0.62), (top + 1.0, 0.50), (top + 1.55, 0.44))
    else:
        levels = ((top - 0.25, 0.70), (top + 0.30, 0.58), (top + 0.80, 0.50))
    rings = []
    for k, (z, r) in enumerate(levels):
        ring = []
        for i in range(n):
            a = i * math.tau / n
            lobe = 1 + 0.16 * math.sin(4 * a + z) + 0.08 * math.sin(7 * a)
            jag = (0.25 * math.sin(2 * a + 0.4) + 0.14 * math.sin(5 * a)) if k == len(levels) - 1 else 0
            ring.append((cx + s * 0.06 + math.cos(a) * r * lobe, 0.06 + math.sin(a) * r * lobe * 0.88, z + jag))
        rings.append(ring)
    m.rings("Broken strangler fig trunk", rings, "growth")
    if s < 0 and m.lod <= 2:
        kit.loft(m, "Snapped fig limb", [(cx - 0.25, 0.1, top + 1.05), (cx - 0.75, 0.15, top + 1.45),
                                         (cx - 1.15, 0.22, top + 1.62)], [0.22, 0.16, 0.11], "growth",
                 m.pick(7, 6, 5))
    if s > 0 and m.lod <= 2:
        # The flying root leaves the trunk, arcs over the outer side and lands far from the road.
        keys = [(cx + 0.35, 0.05, top + 0.55), (cx + 1.25, 0.15, top + 0.55), (cx + 1.95, 0.25, top - 0.6),
                (cx + 2.10, 0.30, 2.2), (cx + 2.14, 0.32, 0.6), (cx + 2.15, 0.35, -0.05)]
        path = kit.spline(keys, m.pick(12, 8, 5))
        kit.loft(m, "Flying fig root", path, [0.30 - 0.12 * j / len(path) for j in range(len(path))], "growth",
                 m.pick(8, 6, 5), wobble=0.05 if m.lod == 0 else 0)
        if m.lod <= 1:
            kit.flange(m, "Flying root foot", [(cx + 1.92, 0.30, 0.9), (cx + 2.12, 0.33, 0.45),
                                               (cx + 2.12, 0.6, 0.12)], 0.18, 0.5, "growth")


def vine(m, s, cx, stack, top, phi, length):
    rad = face(stack, top - 0.1, phi) + 0.06
    x0, y0, z0 = at(s, cx, rad, phi, top - 0.05)
    sway = m.rng.uniform(-0.12, 0.12)
    steps = m.pick(6, 4)
    pts = [(x0 - s * 0.05 * math.cos(phi), y0 - 0.05 * math.sin(phi), z0 + 0.08)]
    for j in range(1, steps + 1):
        t = j / steps
        pts.append((x0 + s * (0.10 * t + sway * math.sin(t * 2.6)) * math.cos(phi),
                    y0 + 0.14 * t * math.sin(phi) + sway * 0.5 * t, z0 - length * t))
    kit.loft(m, "Hanging aerial root", pts, [0.034] + [0.03 - 0.016 * j / steps for j in range(1, steps + 1)],
             "growth", 4)


def ground(m, s, cx):
    """Ferns, a tumbled mossy block and leaf-litter growth at the foot, never on the road."""
    spots = [(1.45, -1.05), (1.6, 0.75), (0.45, -1.15), (-0.3, -1.12)]
    for lx, y in spots[: m.pick(4, 3, 0)]:
        kit.tuft(m, cx + s * lx, y, 0.02, m.pick(5, 4), m.rng.uniform(0.5, 0.7), "moss", 0.09, 0.8)
    if m.lod <= 2:
        m.block("Tumbled mossy course stone", (cx + s * 1.75, 1.15, 0.18), (0.95, 0.72, 0.52), "stone", 0.22,
                s * 0.5)
        if m.lod <= 1:
            m.block("Moss on the tumbled stone", (cx + s * 1.75, 1.15, 0.45), (0.85, 0.62, 0.06), "moss", 0.25,
                    s * 0.5)


def flank(m, s, cx, zs):
    stack, top = pylon(m, s, cx, zs)
    crown(m, s, cx, top)
    roots(m, s, cx, stack, top)
    if m.lod <= 1:
        for phi in [-0.95, -0.45, 0.1, 0.55, 1.0, 1.4][: m.pick(6, 3)]:
            vine(m, s, cx, stack, top, phi, m.rng.uniform(1.4, 3.4))
    ground(m, s, cx)


def post(m, x):
    pts = [(x, -1.10, -0.06), (x + 0.03, -1.12, 0.45), (x - 0.02, -1.10, 0.95), (x + 0.02, -1.12, 1.56)]
    kit.loft(m, "Root-grown tablet post", pts, [0.12, 0.10, 0.10, 0.09], "growth", m.pick(7, 6, 5, 4))


def assemble(m):
    for s, cx, zs in kit.PYLONS:
        flank(m, s, cx, zs)
    kit.plaque(m, post)
    kit.paving(m)
