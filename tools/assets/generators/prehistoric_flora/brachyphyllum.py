"""Brachyphyllum: Mesozoic scale-leaved conifer with cord-like (whipcord) shoots.

Interpretation (form genus of sterile foliage; affinity Cheirolepidiaceae / Araucariaceae
debated): a 7-11 m tree with a straight fibrous trunk and an irregular, ovoid-conical
crown of upswept limbs. Ultimate shoots are thick cords clothed in tiny appressed,
rhombic scale leaves (leaf cushions with short free apices), hanging in loose clumps.
Deliberately unlike the candelabra Araucaria of the forest kit.
"""

from math import cos, pi, sin, sqrt, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, resample, smoothstep, tangent
from .textures import bark_maps

SPEC = {
    "wind": "conifer",
    "atlas_px": 1024,
    "bark_px": 1024,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("secondary_branches", "twigs", "foliage"),
}
FAMILY_SEED = 410101
SPRAYS = ("spray_young", "spray_mature", "spray_mature2", "spray_old")
FOLIAGE = {"young": ((0.30, 0.40, 0.25), (0.47, 0.55, 0.32)),
           "mature": ((0.17, 0.26, 0.19), (0.30, 0.40, 0.27)),
           "old": ((0.20, 0.24, 0.16), (0.36, 0.36, 0.22))}


# Atlas ---------------------------------------------------------------------------------------
def _cord(c, a, b, r0, r1, colors, offset, scale_len):
    """A scale-leaved cord segment: helical rhombic leaf cushions with pale margins."""
    c.layer += 1e-5
    pad = max(r0, r1) + 1.5 / c.n
    win = c.window(min(a[0], b[0]) - pad, min(a[1], b[1]) - pad, max(a[0], b[0]) + pad, max(a[1], b[1]) + pad)
    if win is None:
        return
    sl, uu, vv = win
    dx, dy = b[0] - a[0], b[1] - a[1]
    seg = max(sqrt(dx * dx + dy * dy), 1e-9)
    t = np.clip(((uu - a[0]) * dx + (vv - a[1]) * dy) / (seg * seg), 0.0, 1.0)
    px, py = a[0] + dx * t, a[1] + dy * t
    across = ((uu - a[0]) * -dy + (vv - a[1]) * dx) / seg
    rad = r0 + (r1 - r0) * t
    dist = np.hypot(uu - px, vv - py)
    cover = np.clip((rad - dist) * c.n + 0.5, 0.0, 1.0)
    d = np.clip(across / np.maximum(rad, 1e-6), -1.0, 1.0)
    cyl = np.sqrt(np.clip(1.0 - d * d, 0.0, 1.0))
    s = (offset + t * seg) / scale_len
    p, q = s + np.arcsin(d) / pi * 1.5, s - np.arcsin(d) / pi * 1.5
    fp, fq = p - np.floor(p), q - np.floor(q)
    edge = np.minimum(np.minimum(fp, 1 - fp), np.minimum(fq, 1 - fq))
    cushion = cv.smooth(np.clip(edge * 5.0, 0.0, 1.0))
    apex = np.clip((fp + fq) - 1.0, -1.0, 1.0)
    margin = np.exp(-((edge - 0.09) / 0.035) ** 2)
    base, tip = np.asarray(colors[0], np.float32), np.asarray(colors[1], np.float32)
    tone = np.clip(0.5 + 0.5 * apex, 0, 1)[..., None]
    col = base * (1 - tone) + tip * tone
    col = col * (0.55 + 0.45 * cyl)[..., None] * (0.72 + 0.28 * cushion)[..., None]
    col = col + np.asarray((0.07, 0.08, 0.06), np.float32) * margin[..., None] * cyl[..., None]
    col = col * (0.92 + 0.16 * c.grain[sl])[..., None]
    c._write(sl, cover, np.clip(col, 0, 1), c.layer + 0.016 * cyl + 0.006 * cushion, 0.62)


def _shoot(c, rng, pts, r0, r1, colors, scale_len):
    total = sum(sqrt((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) for a, b in zip(pts, pts[1:]))
    walked = 0.0
    for a, b in zip(pts, pts[1:]):
        seg = sqrt((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2)
        ra, rb = lerp(r0, r1, walked / total), lerp(r0, r1, (walked + seg) / total)
        _cord(c, a, b, ra, rb, colors, walked, scale_len)
        walked += seg
    end = pts[-1]
    c.disc(end, r1 * 1.05, r1 * 1.05, 0.0, colors[1], relief=0.012)


def _spray(c, rng, base, angle, length, width, colors, depth=0):
    """Whipcord spray: a cord axis with alternating, re-branching cord laterals (ovate outline)."""
    bend = rng.uniform(-0.35, 0.35) * (1.0 if depth else 0.6)
    pts, angles = cv.curve(base, angle, length, bend, count=10)
    laterals = (int(rng.uniform(5, 8)), int(rng.uniform(2, 4)), 0)[depth]
    side = 1 if rng.random() < 0.5 else -1
    children = []
    for k in range(laterals):
        t = 0.12 + 0.8 * (k + rng.uniform(0.0, 0.6)) / max(laterals, 1)
        p, a = cv.along(pts, angles, t)
        outline = 4.0 * t * (1.0 - t) ** 0.8 if depth == 0 else (1.0 - t)
        reach = length * rng.uniform(0.45, 0.62) * max(outline, 0.15)
        children.append((p, a + side * rng.uniform(0.5, 0.85), reach))
        side = -side
    for p, a, ln in children:
        if ln > 0.012:
            _spray(c, rng, p, a, ln, width * 0.82, colors, depth + 1)
    tip_colors = (colors[0], tuple(min(1.0, x * 1.12) for x in colors[1])) if depth else colors
    _shoot(c, rng, pts, width, width * 0.7, tip_colors, width * 1.25)


def _twig_strip(c, tile):
    rng = c.rng
    u0, v0, u1, v1 = tile.box
    c.fill(tile.box, (0.33, 0.25, 0.19), noise=0.2)
    for i in range(220):
        x = rng.uniform(u0, u1)
        y = rng.uniform(v0, v1)
        shade = rng.uniform(0.75, 1.25)
        c.stroke((x, y), (x + rng.uniform(-0.002, 0.002), min(v1, y + rng.uniform(0.01, 0.04))), 0.003, 0.002,
                 (0.36 * shade, 0.27 * shade, 0.2 * shade), relief=0.01)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(SPRAYS):
        tile = atlas.tile(name, 0.25 * k, 0.5, 0.25 * (k + 1), 1.0)
        palette = FOLIAGE["young" if k == 0 else "old" if k == 3 else "mature"]
        bx, by = tile.base
        with c.clipped(tile.box):
            _spray(c, rng, (bx, by + 0.004), pi / 2 + rng.uniform(-0.06, 0.06), tile.length * 0.94, 0.0105, palette)
    for name, box, count in (("cluster_a", (0.0, 0.06, 0.375, 0.5), 7), ("cluster_b", (0.375, 0.06, 0.75, 0.5), 7),
                             ("tuft", (0.75, 0.06, 1.0, 0.5), 5)):
        tile = atlas.tile(name, *box)
        bx, by = tile.base
        with c.clipped(tile.box):
            for i in range(count):
                palette = FOLIAGE[["mature", "mature", "young", "old"][i % 4]]
                spread = (i / max(count - 1, 1) - 0.5)
                _spray(c, rng, (bx + spread * tile.width * 0.3, by + 0.01 + rng.uniform(0, 0.04)),
                       pi / 2 - spread * 1.0 + rng.uniform(-0.15, 0.15), tile.length * rng.uniform(0.7, 0.92), 0.0095,
                       palette)
    _twig_strip(c, atlas.tile("twig", 0.0, 0.0, 1.0, 0.05))
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=150.0), atlas


def paint_bark(shape, size=1024):
    """Fibrous, stringy conifer bark: long interlaced ridges and narrow dark fissures."""
    rng = np.random.default_rng(FAMILY_SEED + 7)
    fibres = cv.fbm(rng, size, 20, octaves=4, stretch=10.0)
    ridges = 1.0 - np.abs(cv.fbm(rng, size, 9, octaves=3, stretch=7.0) * 2.0 - 1.0)
    fissure = np.clip((ridges - 0.72) * 6.0, 0.0, 1.0)
    flakes = cv.fbm(rng, size, 6, octaves=3, stretch=2.0)
    height = 0.55 * fibres + 0.35 * (1.0 - fissure) + 0.12 * flakes
    base = np.asarray((0.37, 0.27, 0.21), np.float32)
    grey = np.asarray((0.52, 0.47, 0.42), np.float32)
    mix = np.clip((flakes - 0.45) * 2.5 + fibres * 0.3, 0.0, 1.0)[..., None]
    rgb = base * (1 - mix) + grey * mix
    rgb = rgb * (0.55 + 0.55 * height[..., None]) * (1.0 - 0.45 * fissure[..., None])
    rough = 0.82 + 0.1 * fissure
    tint = (0.5 + 0.5 * shape["tint_r"], 0.5 + 0.5 * shape["tint_g"], 0.5 + 0.5 * shape["tint_b"])
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=7.0)


# Plant ---------------------------------------------------------------------------------------
class Plant:
    """Seeded skeleton (trunk, limbs, branchlets, foliage anchors) meshed per LOD."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = shape["height_m"]
        self.height = h
        self.width = shape["width_scale"]
        lean_dir = horizontal(rng.uniform(0, tau))
        self.trunk_pts = [Vector((0, 0, -0.25))] + [
            Vector((0, 0, h * t)) + lean_dir * (h * 0.025 * t * t) + horizontal(t * 5.0 + seed) * (0.04 * h * t * (1 - t))
            for t in [i / 12 for i in range(1, 13)]]
        self.base_radius = h * 0.024 * (0.85 + 0.3 * self.width)
        crown_base = rng.uniform(0.30, 0.40)
        self.crown_base = crown_base
        self.trunk = (self._trunk_radius(1.0 / h), h * crown_base)
        self.limbs = self._limbs(rng, crown_base)
        self.roots = [(rng.uniform(0, tau), rng.uniform(0.5, 0.9)) for _ in range(5)]

    def _trunk_radius(self, t):
        flare = 1.0 + 0.55 * max(0.0, 1.0 - t / 0.07) ** 2
        return self.base_radius * (1.0 - 0.86 * t) * flare

    def _crown_radius(self, s):
        """Ovoid-conical envelope: widest low in the crown, narrowing to a spire."""
        return self.height * 0.3 * self.width * sin_pow(s) * (1.0 - 0.72 * s)

    def _limbs(self, rng, crown_base):
        count = int(26 * (0.8 + 0.4 * self.shape["density"]))
        curvature = self.shape["curvature"]
        limbs = []
        azimuth = rng.uniform(0, tau)
        for i in range(count):
            t = crown_base + (0.97 - crown_base) * ((i + rng.uniform(0.0, 0.7)) / count) ** 0.85
            azimuth += 2.39996 + rng.uniform(-0.35, 0.35)
            s = (t - crown_base) / (1.0 - crown_base)
            reach = max(self._crown_radius(s) * rng.uniform(0.85, 1.12), self.height * 0.05)
            elevation = lerp(0.38, 0.95, s) + rng.uniform(-0.12, 0.12)
            start = resample(self.trunk_pts, (t * self.height + 0.25) / (self.height + 0.25))
            pts = arc(start, direction(azimuth, elevation), reach / max(0.4, cos(elevation)) * 0.95,
                      gravity=0.45 + 0.6 * curvature, count=6, wobble=0.25 * reach, rng=rng)
            twigs = []
            n_twigs = min(6, max(2, int(reach * 2.0 * (0.8 + 0.4 * self.shape["density"]))))
            side = 1 if rng.random() < 0.5 else -1
            for k in range(n_twigs):
                f = 0.32 + 0.62 * (k + rng.uniform(0, 0.7)) / n_twigs
                anchor = resample(pts, f)
                along = tangent(pts, f)
                lateral = along.cross(UP)
                lateral = lateral.normalized() if lateral.length > 1e-4 else horizontal(azimuth + pi / 2)
                heading = (along * 0.6 + lateral * side * 0.75 + UP * rng.uniform(-0.1, 0.3)).normalized()
                length = reach * rng.uniform(0.32, 0.46) * (1.15 - 0.5 * f)
                twig = arc(anchor, heading, length, gravity=0.6 + 0.8 * curvature, count=4, rng=rng)
                twigs.append((f, twig))
                side = -side
            limbs.append({"t": t, "azimuth": azimuth, "pts": pts, "reach": reach, "twigs": twigs,
                          "seed": rng.randrange(1 << 30)})
        return limbs

    def _bend(self, z):
        return 0.32 * smoothstep(self.height * 0.3, self.height, z)

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        detail = (dict(trunk=10, limb=5, segs=14, root=5, twig=3),
                  dict(trunk=7, limb=4, segs=9, root=4, twig=0),
                  dict(trunk=5, limb=3, segs=6, root=0, twig=0))[lod]
        h = self.height
        radii = [self._trunk_radius(max(p.z, 0.0) / h) for p in self.trunk_pts]
        radii[-1] = 0.02
        bends = [self._bend(p.z) for p in self.trunk_pts]
        wood.tube(self.trunk_pts, radii, bends, detail["trunk"], tile_len=1.6, segments=detail["segs"], apex=True,
                  profile=lambda t, a: 1.0 + 0.10 * max(0.0, 1 - t / 0.12) * cos(a * 5.0))
        for azimuth, reach in self.roots[: detail["root"] and 5]:
            start = Vector((0, 0, 0.32)) + horizontal(azimuth) * self.base_radius * 0.5
            pts = arc(start, (horizontal(azimuth) - UP * 0.5).normalized(), reach * h * 0.09, gravity=-0.25, count=4)
            wood.tube(pts, [self.base_radius * 0.5, self.base_radius * 0.42, self.base_radius * 0.3,
                            self.base_radius * 0.18, 0.02], [0.0] * 5, detail["root"], tile_len=0.8, segments=3,
                      apex=True)
        for limb in self.limbs:
            self._limb(wood, canopy, limb, detail, lod)
        return wood, canopy

    def _limb(self, wood, canopy, limb, detail, lod):
        rng = Random(limb["seed"])
        pts = limb["pts"]
        start_bend = self._bend(pts[0].z)
        r0 = max(0.022, self._trunk_radius(limb["t"]) * rng.uniform(0.24, 0.36))
        count = len(pts)
        wood.tube(pts, [lerp(r0, 0.012, i / (count - 1)) for i in range(count)],
                  [lerp(start_bend, 0.75, (i / (count - 1)) ** 0.8) for i in range(count)],
                  detail["limb"], tile_len=1.0, segments=(4, 3, 2)[lod], apex=True)
        centre = Vector((pts[0].x * 0.0, pts[0].y * 0.0, pts[0].z - 0.35 * limb["reach"]))
        twig_tile = self.atlas.tiles["twig"]
        age = self.shape["leaf_age"]
        droop = 0.35 + 0.5 * self.shape["curvature"]
        rows = 1 if lod == 2 else 2
        for f, twig in limb["twigs"]:
            bend0 = lerp(start_bend, 0.75, f)
            if lod == 2 and f < 0.5:
                continue
            if detail["twig"]:
                canopy.tube(twig, [0.011, 0.008, 0.006, 0.004, 0.003], [lerp(bend0, 1.0, i / 4) for i in range(5)],
                            detail["twig"], uv_box=twig_tile.box, segments=2, apex=True, cap=True)
            self._foliage(canopy, rng, twig, bend0, centre, age, lod, droop, rows)
        # Inner fill clump on the limb and a cluster tuft at its tip keep the crown massive.
        for f, scale, name in ((0.5, 0.55, "cluster_a"), (1.0, 0.6, "tuft" if lod else "cluster_b")):
            if lod == 2 and f < 1.0:
                continue
            tile = self.atlas.tiles[name]
            anchor = resample(pts, f)
            heading = tangent(pts, f)
            out = (anchor - centre)
            out.z *= 0.4
            out = out.normalized()
            length = limb["reach"] * scale * (1.3 if lod == 2 else 1.0)
            canopy.card(anchor - heading * length * 0.3, (heading + out * 0.4 + UP * 0.3).normalized(), heading.cross(UP),
                        length, length * tile.aspect, tile, bend=(lerp(start_bend, 0.75, f), 1.0), droop=droop,
                        twist=rng.uniform(-0.4, 0.4), outward=centre, soft=0.5, rows=rows, face=(out + UP).normalized())

    def _foliage(self, canopy, rng, twig, bend0, centre, age, lod, droop, rows):
        counts = (3, 1, 1)[lod]
        size = self.height * (0.072, 0.12, 0.17)[lod] * (0.9 + 0.2 * self.width)
        for k in range(counts):
            f = 0.75 if lod else 0.25 + 0.75 * (k + rng.uniform(0, 0.7)) / counts
            anchor = resample(twig, f)
            heading = tangent(twig, f)
            out = anchor - centre
            out.z *= 0.3
            out = out.normalized()
            hang = (heading * 0.6 + out * 0.4 - UP * rng.uniform(0.1, 0.55)).normalized()
            tile = self.atlas.tiles[("cluster_a", "cluster_b")[k % 2] if lod else age_tile(rng, age, SPRAYS)]
            length = size * rng.uniform(0.82, 1.18)
            side = hang.cross(UP)
            side = side if side.length > 1e-3 else heading.cross(UP)
            canopy.card(anchor - hang * 0.04, hang, side, length, length * tile.aspect, tile,
                        bend=(lerp(bend0, 1.0, f), 1.0), droop=droop, twist=rng.uniform(-0.8, 0.8),
                        cup=rng.uniform(-0.15, 0.2), outward=centre, soft=0.5, rows=rows, face=(out + UP).normalized())


def sin_pow(s):
    return sin(pi * min(max(s, 0.0), 1.0) ** 0.55)
