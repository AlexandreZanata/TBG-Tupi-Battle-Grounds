"""Pityophyllum: a narrow, spire-crowned pinacean conifer of cold uplands, often snow-laden.

Interpretation (Pityophyllum is a Mesozoic form genus for linear, pine-family needle
leaves; the habit follows living cold-climate spruces): a straight, tapering trunk with
regular whorls of branches that sweep down and turn their tips up, clothed in flat,
brush-like sprays of short needles. The narrow spire sheds snow, so snow lies as long
pillows along the upper side of every tier and as a cap on the leader (`snow`). Cold
wind stunts and flags exposed trees (low `width_scale`, high `curvature`).
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from . import weathering as wx
from . import woods
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, direction, horizontal, lerp, resample, smoothstep, tangent

SPEC = {
    "wind": "conifer",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("secondary_branches", "twigs", "foliage"),
}
FAMILY_SEED = 660606
NEEDLES = {"young": ((0.22, 0.32, 0.22), (0.34, 0.44, 0.30)),
           "mature": ((0.10, 0.18, 0.14), (0.17, 0.27, 0.20)),
           "old": ((0.14, 0.18, 0.12), (0.24, 0.26, 0.17))}
TWIG = (0.30, 0.22, 0.16)


def _brush(c, rng, base, angle, length, width, colors, depth=0, laterals=(2, 4)):
    """A flat needle spray: a twig axis with two-ranked short needles and forking side shoots."""
    pts, angles = cv.curve(base, angle, length, rng.uniform(-0.2, 0.2), count=10)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        c.stroke(a, b, width * 0.22 * (1 - 0.5 * i / 10), width * 0.22 * (1 - 0.5 * (i + 1) / 10), TWIG, relief=0.008,
                 shade=0.4)
    count = max(6, int(length / (width * 0.22)))
    for k in range(count):
        t = (k + rng.random()) / count
        p, a = cv.along(pts, angles, t)
        tone = 1.0 - 0.25 * t
        for side in (-1, 1):
            ln = width * rng.uniform(0.85, 1.1) * (1.0 - 0.35 * t)
            col0 = fr.shade(colors[0], tone * rng.uniform(0.85, 1.15))
            c.blade(p, a + side * rng.uniform(0.75, 1.1), ln, ln * 0.12, fr.linear(0.25, 0.7), col0, colors[1],
                    relief=0.007, rough=0.6, mottling=0.08)
        if rng.random() < 0.3:
            c.blade(p, a + rng.uniform(-0.3, 0.3), width * 0.8, width * 0.1, fr.linear(0.25, 0.7), colors[0],
                    colors[1], relief=0.009, rough=0.6)
    if depth < 2:
        count = rng.randint(*laterals)
        for k in range(count):
            t = 0.1 + 0.75 * (k + rng.uniform(0.0, 0.6)) / count
            p, a = cv.along(pts, angles, t)
            side = 1 if k % 2 else -1
            _brush(c, rng, p, a + side * rng.uniform(0.6, 0.9), length * rng.uniform(0.42, 0.58) * (1 - 0.55 * t),
                   width * 0.85, colors, depth + 1)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    names = ("spray_young", "spray_mature", "spray_old")
    for k, name in enumerate(names):
        tile = atlas.tile(name, k / 3, 0.4, (k + 1) / 3, 1.0)
        palette = NEEDLES["young" if k == 0 else "old" if k == 2 else "mature"]
        bx, by = tile.base
        with c.clipped(tile.box):
            _brush(c, rng, (bx, by + 0.004), pi / 2 + rng.uniform(-0.05, 0.05), tile.length * 0.95, tile.width * 0.1,
                   palette, laterals=(5, 7))
    tile = atlas.tile("tier", 0.0, 0.08, 0.6, 0.4)
    bx, by = tile.base
    with c.clipped(tile.box):
        for j in range(5):
            f = j / 4 - 0.5
            _brush(c, rng, (bx + f * tile.width * 0.3, by + 0.004), pi / 2 - f * 1.4, tile.length * 0.92, 0.024,
                   NEEDLES["mature" if j % 2 else "old"])
    if shape["snow"] > 0.0:
        wx.hoarfrost(c, shape["snow"] * 0.7, FAMILY_SEED + 1)
    atlas.tile("snow", 0.6, 0.08, 1.0, 0.4)
    wx.paint_snow(c, atlas.tiles["snow"].box, FAMILY_SEED + 2)
    c.fill((0.0, 0.0, 1.0, 0.06), TWIG, height=0.01, rough=0.85, noise=0.25)
    atlas.tile("twig", 0.0, 0.0, 1.0, 0.06)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=120.0), atlas


def paint_bark(shape, size=512):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return woods.living_bark(FAMILY_SEED + 3, size, base=(0.32, 0.25, 0.20), tint=tint, plates=0.9)


class Plant:
    """Whorled conifer: trunk to the leader, tiers of down-swept branches with upturned tips."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = self.width = shape["width_scale"]
        self.r_base = h * 0.022 * (0.8 + 0.4 * w)
        self.flag = horizontal(rng.uniform(0, tau))
        lean = self.flag * (0.02 * h * shape["curvature"])
        self.trunk_pts = [Vector((0, 0, -0.3))] + [Vector((0, 0, h * t)) + lean * t * t + horizontal(seed + 5 * t) * (0.01 * h * sin(pi * t))
                                                   for t in [i / 12 for i in range(1, 13)]]
        self.crown_base = rng.uniform(0.08, 0.16)
        self.trunk = (self._radius(1.0 / h), h * self.crown_base)
        self.branches = []
        tiers = int(h / 0.5 * (0.85 + 0.3 * shape["density"]))
        tiers = max(8, min(tiers, 18))
        phase = rng.uniform(0, tau)
        for i in range(tiers):
            t = lerp(self.crown_base, 0.96, (i + 0.5) / tiers)
            s = (t - self.crown_base) / (1.0 - self.crown_base)
            count = rng.randint(4, 5) if s < 0.85 else 3
            phase += rng.uniform(0.6, 1.1)
            for k in range(count):
                az = phase + tau * k / count + rng.uniform(-0.25, 0.25)
                # Exposed trees are flagged: branches on the windward side stay short.
                windward = max(0.0, -horizontal(az).dot(self.flag))
                reach = self._envelope(s) * rng.uniform(0.85, 1.1) * (1.0 - 0.45 * windward * shape["curvature"])
                self.branches.append(self._branch(rng, t, s, az, reach))
        self.snow_amount = shape["snow"]

    def _envelope(self, s):
        """Narrow spire: widest just above the crown base, straight-sided to the leader."""
        w = self.height * 0.25 * self.width
        return w * min(1.0, 0.6 + s / 0.1 * 0.4) * (1.0 - s) ** 0.9 + 0.1

    def _radius(self, t):
        t = min(max(t, 0.0), 1.0)
        flare = 1.0 + 0.5 * max(0.0, 1.0 - t / 0.06) ** 2
        return max(self.r_base * (1.0 - 0.94 * t) * flare, 0.012)

    def _branch(self, rng, t, s, az, reach):
        start = resample(self.trunk_pts, (t * self.height + 0.3) / (self.height + 0.3))
        sag = lerp(0.55, 0.15, s) + 0.25 * self.shape["curvature"]
        pts = [start]
        for j in range(1, 6):
            f = j / 5
            drop = -reach * sag * sin(f * pi * 0.75) * 0.6 + reach * 0.18 * max(0.0, f - 0.6) / 0.4 * (1 - s * 0.5)
            pts.append(start + horizontal(az + 0.08 * sin(f * 3)) * reach * f + UP * (drop + reach * 0.05 * f))
        return {"t": t, "s": s, "az": az, "reach": reach, "pts": pts, "seed": rng.randrange(1 << 30),
                "r": max(self._radius(t) * rng.uniform(0.28, 0.4), 0.012)}

    def _bend(self, z):
        return 0.3 * smoothstep(self.height * 0.15, self.height, z)

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        h = self.height
        radii = [self._radius(max(p.z, 0.0) / h) for p in self.trunk_pts]
        radii[-1] = 0.01
        wood.tube(self.trunk_pts, radii, [self._bend(p.z) for p in self.trunk_pts], (10, 7, 5)[lod], tile_len=1.4,
                  segments=(14, 9, 6)[lod], apex=True)
        twig = self.atlas.tiles["twig"]
        keep = (1.0, 0.62, 0.5)[lod]
        for i, branch in enumerate(self.branches):
            if int((i + 1) * keep) == int(i * keep):
                continue
            pts = branch["pts"]
            b0 = self._bend(pts[0].z)
            bends = [lerp(b0, min(1.0, b0 + 0.55), (j / 4) ** 1.2) for j in range(5)]
            if lod == 0 and branch["s"] < 0.6:
                wood_r = branch["r"]
                canopy.tube(pts[:5], [wood_r * (1 - 0.8 * j / 4) for j in range(5)], bends, 4, uv_box=twig.box,
                            segments=3, apex=True)
            self._sprays(canopy, branch, bends, lod)
            if self.snow_amount > 0.0:
                self._snow(canopy, branch, bends, lod)
        return wood, canopy

    def _sprays(self, canopy, branch, bends, lod):
        """One broad spray over the whole tier plus smaller sprays layered at its outer half."""
        rng = Random(branch["seed"])
        pts, reach = branch["pts"], branch["reach"]
        rows = (2, 2, 1)[lod]
        centre = Vector((0.0, 0.0, pts[0].z - 0.25 * reach))
        names = ("spray_young", "spray_mature", "spray_old")
        layout = ((0.08, 1.0, 1), (0.45, 0.62, 0), (0.3, 0.6, 2))[: (3, 2, 1)[lod]]
        for k, (f, scale, age) in enumerate(layout):
            anchor = resample(pts, f)
            head = (pts[-1] - anchor).normalized() if k == 0 else tangent(pts, f)
            side = head.cross(UP)
            side = side.normalized() if side.length > 1e-4 else horizontal(branch["az"] + pi / 2)
            if k:
                head = (head + side * rng.choice((-0.55, 0.55))).normalized()
                side = head.cross(UP).normalized()
            tile = self.atlas.tiles[names[age if k else rng.choice((1, 1, 2))]]
            grow = (1.0, 1.1, 1.3)[lod]
            length = reach * scale * grow * rng.uniform(0.95, 1.08)
            canopy.card(anchor - head * 0.05, (head + UP * 0.06).normalized(), side, length,
                        length * tile.aspect * (1.3, 1.45, 1.75)[lod], tile,
                        bend=(lerp(bends[0], bends[-1], f), bends[-1]), flutter=(0.1, 0.8), droop=0.2,
                        twist=rng.uniform(-0.25, 0.25), cup=-0.15, outward=centre, soft=0.45, rows=rows, thick=0.003,
                        face=UP)

    def _snow(self, canopy, branch, bends, lod):
        """A pillow of snow along the upper side of the tier, thick near the trunk, thin at the tip."""
        pts, reach = branch["pts"], branch["reach"]
        amount = self.snow_amount
        run = [p + UP * (0.06 + 0.02 * j) for j, p in enumerate(pts[1:5] if lod < 2 else pts[1:4:2])]
        n = len(run)
        widths = [max(reach * 0.24 * (1 - 0.5 * j / max(n - 1, 1)), 0.05) for j in range(n)]
        thick = [(0.03 + 0.05 * amount) * (1 - 0.45 * j / max(n - 1, 1)) * (0.6 + 0.4 * self.width) for j in range(n)]
        wx.pillow(canopy, run, widths, thick, self.atlas.tiles["snow"], bends[1:1 + n] if lod < 2 else bends[1:4:2],
                  sides=(5, 5, 4)[lod], sag=0.3)
