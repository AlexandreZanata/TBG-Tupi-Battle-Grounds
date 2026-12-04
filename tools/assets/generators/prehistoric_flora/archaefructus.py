"""Archaefructus: aquatic early angiosperm with dissected leaves and naked reproductive axes.

Interpretation (Archaefructus liaoningensis / sinensis, Yixian Formation, Early Cretaceous;
habit and the meaning of the axes are debated): a slender herb rooted in pond mud. Thin,
sparsely branched stems carry alternate, finely dissected leaves whose ultimate segments are
narrow and thread-like (likely submerged). Stems end in elongate reproductive axes held above
the water: paired stamens on short filaments on the lower part, conduplicate carpels that
ripen into small pod-like follicles on the upper part; no petals or sepals. Herbaceous: one
canopy primitive whose stems sample an opaque strip of the atlas.
"""

from math import cos, pi, sin, tau
from random import Random

from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, resample, safe_droop, tangent

SPEC = {
    "wind": "aquatic",
    "atlas_px": 512,
    "lods": 3,
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 501010
LEAVES = ("leaf_young", "leaf_mature", "leaf_mature2", "leaf_old")
PALETTE = {"young": ((0.33, 0.44, 0.20), (0.45, 0.53, 0.25)),
           "mature": ((0.22, 0.34, 0.15), (0.32, 0.43, 0.19)),
           "old": ((0.38, 0.36, 0.18), (0.50, 0.45, 0.22))}
CARPEL = ((0.42, 0.46, 0.22), (0.55, 0.53, 0.27))
ANTHER = ((0.62, 0.55, 0.30), (0.72, 0.63, 0.36))


def _segment(c, rng, p, a, ln, t, side, colors, depth):
    """Thread-like ultimate segments, forking once or twice (dissected lamina)."""
    c.blade(p, a, ln, 0.0026, fr.linear(0.3, 0.8), colors[0], colors[1], relief=0.008, rough=0.6)
    if depth > 0 and ln > 0.01:
        tip = (p[0] + ln * 0.55 * cos(a), p[1] + ln * 0.55 * sin(a))
        for s in (-1, 1):
            _segment(c, rng, tip, a + s * rng.uniform(0.3, 0.6), ln * 0.6, t, side, colors, depth - 1)


def _leaf(c, rng, tile, colors):
    bx, by = tile.base
    length = tile.length * 0.95

    def pinna(c, rng, p, a, ln, t, side):
        _segment(c, rng, p, a, ln * 0.6, t, side, colors, 2 if t < 0.7 else 1)

    # Short petiole, then a rachis with alternate, forking filiform pinnae.
    c.stroke((bx, by), (bx, by + length * 0.18), tile.width * 0.02, tile.width * 0.016, fr.shade(colors[0], 0.85),
             relief=0.01)
    fr.pinnate(c, rng, (bx, by + length * 0.16), pi / 2 + rng.uniform(-0.05, 0.05), length * 0.84, tile.width * 0.014,
               pinna, 10, lambda t: 0.36 * (1.0 - 0.55 * t) + 0.05, insert=0.8, bend=rng.uniform(-0.15, 0.15),
               rachis_color=fr.shade(colors[0], 0.85), start=0.02, alternate=0.5)


def _axis(c, rng, tile, carpels, stamens):
    """Reproductive axis: paired stamens low, beaked pod-like carpels above, no perianth."""
    bx, by = tile.base
    length = tile.length * 0.96
    c.stroke((bx, by), (bx, by + length), tile.width * 0.035, tile.width * 0.02, (0.32, 0.38, 0.18), relief=0.012)
    for k in range(stamens):
        y = by + length * (0.08 + 0.3 * k / max(stamens - 1, 1))
        for side in (-1, 1):
            a = pi / 2 - side * rng.uniform(0.6, 0.9)
            tip = (bx + cos(a) * tile.width * 0.16, y + sin(a) * tile.width * 0.16)
            c.stroke((bx, y), tip, tile.width * 0.008, tile.width * 0.006, (0.40, 0.42, 0.22), relief=0.006)
            c.blade(tip, a, tile.width * 0.1, tile.width * 0.025, fr.linear(0.2, 0.7), ANTHER[0], ANTHER[1],
                    relief=0.01, rough=0.66)
    for k in range(carpels):
        f = 0.45 + 0.52 * k / max(carpels - 1, 1)
        y = by + length * f
        side = 1 if k % 2 else -1
        a = pi / 2 - side * rng.uniform(0.25, 0.5)
        size = tile.width * rng.uniform(0.26, 0.32) * (1.0 - 0.3 * (f - 0.45))
        c.blade((bx, y), a, size, size * 0.24, fr.lanceolate(0.6), CARPEL[0], CARPEL[1], midrib=0.0015, relief=0.014,
                rough=0.62, fold=0.12)
    c.blade((bx, by + length * 0.93), pi / 2, tile.width * 0.2, tile.width * 0.055, fr.lanceolate(0.6), CARPEL[0],
            CARPEL[1], relief=0.014)


def _stem_strip(c, tile):
    rng = c.rng
    u0, v0, u1, v1 = tile.box
    c.fill(tile.box, (0.30, 0.36, 0.17), noise=0.15)
    for _ in range(90):
        x = rng.uniform(u0, u1)
        y = rng.uniform(v0, v1)
        shade = rng.uniform(0.8, 1.2)
        c.stroke((x, y), (x, min(v1, y + rng.uniform(0.02, 0.06))), 0.002, 0.0015,
                 (0.33 * shade, 0.40 * shade, 0.19 * shade), relief=0.008)


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(LEAVES):
        tile = atlas.tile(name, 0.25 * k, 0.5, 0.25 * (k + 1), 1.0)
        with c.clipped(tile.box):
            _leaf(c, rng, tile, PALETTE["young" if k == 0 else "old" if k == 3 else "mature"])
    for name, box, carpels, stamens in (("axis", (0.0625, 0.0, 0.25, 0.5), 9, 4),
                                        ("axis_young", (0.25, 0.0, 0.4375, 0.5), 6, 3)):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            _axis(c, rng, tile, carpels, stamens)
    _stem_strip(c, atlas.tile("stem", 0.0, 0.0, 0.0625, 0.5))
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=80.0), atlas


class Plant:
    """Few slender stems from one rooting point; leaves alternate, axes at every tip."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.shoots = []
        az = rng.uniform(0, tau)
        for k in range(3 + int(3 * shape["density"])):
            az += 2.39996 + rng.uniform(-0.3, 0.3)
            base = horizontal(az) * rng.uniform(0.0, 0.05) * w - UP * 0.05
            tall = h * rng.uniform(0.6, 0.85) if k else h * 0.85
            heading = direction(az, pi / 2 - rng.uniform(0.08, 0.35) * w)
            pts = arc(base, heading, tall + 0.05, gravity=0.15 * shape["curvature"], count=8, wobble=0.015, rng=rng)
            self.shoots.append(self._shoot(rng, pts, h * 0.005, tall))
            if rng.random() < 0.4 + 0.4 * shape["density"]:
                f = rng.uniform(0.35, 0.6)
                start = resample(pts, f)
                side = direction(az + rng.choice((-1, 1)) * rng.uniform(0.6, 1.2), pi / 2 - rng.uniform(0.4, 0.7))
                branch = arc(start, side, tall * (1 - f) * rng.uniform(0.8, 1.0), gravity=-0.25, count=6, rng=rng)
                self.shoots.append(self._shoot(rng, branch, h * 0.004, tall * (1 - f), lateral=True))
        self.trunk = (0.0, 0.0)

    def _shoot(self, rng, pts, radius, tall, lateral=False):
        h = self.height
        leaves = []
        n = max(4, int(tall / (0.045 * h + 0.012)))
        az = rng.uniform(0, tau)
        for i in range(n):
            f = (0.12 if not lateral else 0.08) + 0.68 * (i + rng.uniform(0, 0.5)) / n
            az += 2.4 + rng.uniform(-0.2, 0.2)
            leaves.append({"f": f, "az": az, "elev": rng.uniform(0.15, 0.6),
                           "length": h * rng.uniform(0.2, 0.3) * lerp(1.15, 0.7, f),
                           "tile": age_tile(rng, self.shape["leaf_age"] * lerp(1.4, 0.6, f), LEAVES)})
        axis = {"tile": "axis" if rng.random() < 0.65 else "axis_young", "length": h * rng.uniform(0.14, 0.2),
                "spin": rng.uniform(0, tau)}
        return {"pts": pts, "radius": radius, "leaves": leaves, "axis": axis, "tall": tall}

    def mesh(self, lod):
        canopy = PlantMesh()
        stem_tile = self.atlas.tiles["stem"]
        sides, segs = (5, 3, 3)[lod], (6, 4, 2)[lod]
        keep = (1.0, 0.75, 0.3)[lod]
        for shoot in self.shoots:
            pts = shoot["pts"]
            n = len(pts)
            bends = [max(0.0, p.z / self.height) ** 1.3 for p in pts]
            canopy.tube(pts, [shoot["radius"] * lerp(1.0, 0.55, i / (n - 1)) for i in range(n)], bends, sides,
                        uv_box=stem_tile.box, segments=segs, apex=False, cap=True)
            for i, leaf in enumerate(shoot["leaves"]):
                if int((i + 1) * keep) == int(i * keep):
                    continue
                self._leaf(canopy, shoot, leaf, lod)
            self._axis(canopy, shoot, lod)
        return None, canopy

    def _leaf(self, canopy, shoot, leaf, lod):
        tile = self.atlas.tiles[leaf["tile"]]
        anchor = resample(shoot["pts"], leaf["f"])
        origin = anchor + horizontal(leaf["az"]) * shoot["radius"]
        grow = (1.0, 1.08, 1.2)[lod]
        length = leaf["length"] * grow
        droop = safe_droop(origin.z, leaf["elev"], length, 0.25 + 0.4 * self.shape["curvature"], floor=0.02)
        bend = max(0.0, anchor.z / self.height) ** 1.3
        canopy.card(origin, direction(leaf["az"], leaf["elev"]), horizontal(leaf["az"] + pi / 2), length,
                    length * tile.aspect * grow, tile, bend=(bend, min(1.0, bend + 0.3)), flutter=(0.2, 1.0),
                    droop=droop, cup=0.1, outward=anchor - UP * 0.2, soft=0.4, rows=(2, 1, 1)[lod], thick=0.0015,
                    face=UP)

    def _axis(self, canopy, shoot, lod):
        axis = shoot["axis"]
        tile = self.atlas.tiles[axis["tile"]]
        tip = shoot["pts"][-1]
        d = tangent(shoot["pts"], 1.0)
        d = (d + UP * 0.6).normalized()
        cards = (2, 2, 1)[lod]
        for k in range(cards):
            side = horizontal(axis["spin"] + k * pi / 2)
            side = (side - d * side.dot(d)).normalized()
            canopy.card(tip - d * 0.004, d, side, axis["length"], axis["length"] * tile.aspect, tile,
                        bend=(1.0, 1.0), flutter=(0.3, 0.7), rows=2 if lod < 2 else 1, thick=0.0015,
                        face=side.cross(d), outward=tip - UP * 0.2, soft=0.45)
