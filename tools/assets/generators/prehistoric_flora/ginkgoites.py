"""Ginkgoites: Mesozoic ginkgophyte tree with fan leaves clustered on short shoots.

Interpretation (form genus for Ginkgo-like leaves; whole-plant habit inferred from living
Ginkgo and fossil short shoots): an 8-12 m tree with a grey, corky trunk, a sparse open
crown of ascending limbs and long shoots, and leaves held in tufts on stubby spur shoots
all along the older wood. Laminae are wedge-shaped fans with radiating dichotomous veins,
more deeply dissected (two to four lobes) than in the living species.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, age_tile, arc, direction, horizontal, lerp, resample, smoothstep, tangent
from .textures import bark_maps

SPEC = {
    "wind": "tree",
    "atlas_px": 1024,
    "bark_px": 1024,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("secondary_branches", "twigs", "foliage"),
}
FAMILY_SEED = 420202
SPURS = ("spur_young", "spur_mature", "spur_old")
LEAF = {"young": ((0.42, 0.52, 0.26), (0.55, 0.62, 0.33)),
        "mature": ((0.26, 0.38, 0.18), (0.38, 0.49, 0.24)),
        "old": ((0.50, 0.48, 0.20), (0.70, 0.60, 0.26))}
SPUR_WOOD = (0.36, 0.31, 0.25)


# Atlas ---------------------------------------------------------------------------------------
def _leaf(c, rng, base, angle, petiole, radius, palette, lobes):
    tip = (base[0] + cos(angle) * petiole, base[1] + sin(angle) * petiole)
    c.stroke(base, tip, radius * 0.045, radius * 0.035, (0.36, 0.40, 0.20), relief=0.008)
    col0, col1 = palette
    jitter = rng.uniform(0.92, 1.08)
    c.fan((tip[0] - cos(angle) * radius * 0.04, tip[1] - sin(angle) * radius * 0.04), angle + rng.uniform(-0.08, 0.08),
          radius * rng.uniform(0.9, 1.08), rng.uniform(1.9, 2.4), tuple(x * jitter for x in col0),
          tuple(x * jitter for x in col1), lobes=lobes, sinus=rng.uniform(0.5, 0.78), veins=30)


def _spur(c, rng, base, scale, palette, leaves=5, spread=1.25, heading=pi / 2):
    """Stubby short shoot crowned by a tuft of long-petioled fan leaves."""
    knob = (base[0] + cos(heading) * scale * 0.12, base[1] + sin(heading) * scale * 0.12)
    c.stroke(base, knob, scale * 0.05, scale * 0.045, SPUR_WOOD, relief=0.02)
    for ring in range(3):
        y = 0.03 + ring * 0.035
        c.stroke((knob[0] - scale * 0.045, base[1] + scale * y), (knob[0] + scale * 0.045, base[1] + scale * y),
                 scale * 0.008, scale * 0.008, (0.28, 0.24, 0.19), relief=0.01)
    order = sorted(range(leaves), key=lambda k: abs(k - (leaves - 1) / 2), reverse=True)
    for k in order:
        f = k / max(leaves - 1, 1) - 0.5
        angle = heading + f * spread * 2 + rng.uniform(-0.12, 0.12)
        _leaf(c, rng, knob, angle, scale * rng.uniform(0.3, 0.42), scale * rng.uniform(0.26, 0.33), palette,
              rng.choice((2, 3, 4, 4)))
    c.disc(knob, scale * 0.055, scale * 0.06, heading, SPUR_WOOD, relief=0.02)


def _long_shoot(c, rng, base, length, palettes, heading=pi / 2):
    pts, angles = cv.curve(base, heading, length, rng.uniform(-0.25, 0.25), count=12)
    spurs = []
    side = 1
    for k in range(5):
        t = 0.12 + 0.8 * k / 4
        p, a = cv.along(pts, angles, t)
        spurs.append((p, a + side * rng.uniform(0.7, 1.0), rng.choice(palettes)))
        side = -side
    for p, a, pal in spurs:
        _spur(c, rng, p, length * 0.42, pal, leaves=int(rng.uniform(3, 5)), spread=0.9, heading=a)
    for i, (p0, p1) in enumerate(zip(pts, pts[1:])):
        w = length * 0.022 * (1 - 0.6 * i / len(pts))
        c.stroke(p0, p1, w, w * 0.92, SPUR_WOOD, relief=0.02)
    _spur(c, rng, pts[-1], length * 0.42, palettes[0], leaves=4, spread=0.8, heading=angles[-1])


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    boxes = {"spur_young": (0.0, 0.28, 0.25, 0.5), "spur_mature": (0.25, 0.28, 0.5, 0.5),
             "spur_old": (0.0, 0.06, 0.25, 0.28), "spur_mature2": (0.25, 0.06, 0.5, 0.28)}
    for name, box in boxes.items():
        tile = atlas.tile(name, *box)
        palette = LEAF["young" if "young" in name else "old" if "old" in name else "mature"]
        with c.clipped(tile.box):
            bx, by = tile.base
            _spur(c, rng, (bx, by + 0.004), tile.length * 1.05, palette, leaves=int(rng.uniform(5, 7)))
    for name, box in (("shoot_a", (0.0, 0.5, 0.25, 1.0)), ("shoot_b", (0.25, 0.5, 0.5, 1.0))):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            bx, by = tile.base
            _long_shoot(c, rng, (bx, by + 0.004), tile.length * 0.86, (LEAF["mature"], LEAF["young"], LEAF["mature"]))
    for name, box, count in (("cluster_a", (0.5, 0.5, 1.0, 1.0), 9), ("cluster_b", (0.5, 0.06, 1.0, 0.5), 9)):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            bx, by = tile.base
            for k in range(count):
                f = k / (count - 1) - 0.5
                pal = LEAF[("mature", "young", "mature", "old")[k % 4] if name == "cluster_b" else
                           ("mature", "mature", "young")[k % 3]]
                p = (bx + f * tile.width * 0.55, by + 0.02 + rng.uniform(0.0, 0.25) * tile.length * (1 - abs(f)))
                _spur(c, rng, p, tile.length * rng.uniform(0.42, 0.55), pal, leaves=int(rng.uniform(4, 6)),
                      spread=1.0, heading=pi / 2 - f * 1.3)
    twig = atlas.tile("twig", 0.0, 0.0, 1.0, 0.05)
    c.fill(twig.box, (0.40, 0.36, 0.31), noise=0.25)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=120.0), atlas


def paint_bark(shape, size=1024):
    """Grey, corky ginkgophyte bark: irregular vertical fissures between flat interlaced plates."""
    rng = np.random.default_rng(FAMILY_SEED + 7)
    network = np.abs(cv.fbm(rng, size, 7, octaves=4, stretch=4.5) * 2.0 - 1.0)
    fissure = np.clip(1.0 - network * 7.0, 0.0, 1.0)
    plates = cv.fbm(rng, size, 14, octaves=3, stretch=2.0)
    lichen = np.clip((cv.fbm(rng, size, 5, octaves=3) - 0.58) * 5.0, 0.0, 1.0)
    height = 0.6 * (1.0 - fissure) + 0.3 * plates
    grey = np.asarray((0.46, 0.43, 0.38), np.float32)
    brown = np.asarray((0.33, 0.27, 0.21), np.float32)
    rgb = grey * (0.75 + 0.35 * plates[..., None]) * (1.0 - 0.55 * fissure[..., None]) + brown * 0.25 * fissure[..., None]
    rgb = rgb * (1 - 0.3 * lichen[..., None]) + np.asarray((0.52, 0.55, 0.42), np.float32) * 0.3 * lichen[..., None]
    rough = 0.8 + 0.12 * fissure
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=6.5)


# Plant ---------------------------------------------------------------------------------------
class Plant:
    """Seeded leader, ascending limbs and long shoots; leaf tufts dot all the older wood."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        self.width = shape["width_scale"]
        lean = horizontal(rng.uniform(0, tau))
        phase = rng.uniform(0, tau)
        self.trunk_pts = [Vector((0, 0, -0.25))] + [
            Vector((0, 0, h * t * 0.96)) + lean * (0.03 * h * t * t) + horizontal(phase + t * 7.0) * (0.035 * h * t)
            for t in [i / 12 for i in range(1, 13)]]
        self.base_radius = h * 0.021 * (0.85 + 0.3 * self.width)
        self.crown_base = rng.uniform(0.22, 0.32)
        self.trunk = (self._trunk_radius(1.0 / h), h * self.crown_base)
        self.limbs = self._limbs(rng)
        self.roots = [(rng.uniform(0, tau) + k * tau / 5, rng.uniform(0.5, 0.9)) for k in range(5)]

    def _trunk_radius(self, t):
        flare = 1.0 + 0.5 * max(0.0, 1.0 - t / 0.07) ** 2
        return self.base_radius * (1.0 - 0.82 * t) * flare

    def _limbs(self, rng):
        count = int(9 * (0.8 + 0.4 * self.shape["density"]))
        curv = self.shape["curvature"]
        limbs = []
        az = rng.uniform(0, tau)
        for i in range(count):
            t = self.crown_base + (0.88 - self.crown_base) * (i + rng.uniform(0.0, 0.8)) / count
            az += 2.39996 + rng.uniform(-0.5, 0.5)
            s = (t - self.crown_base) / (1 - self.crown_base)
            length = self.height * self.width * lerp(0.42, 0.2, s) * rng.uniform(0.85, 1.15)
            elev = lerp(0.55, 0.95, s) + rng.uniform(-0.15, 0.15)
            start = resample(self.trunk_pts, (t * self.height + 0.25) / (self.height + 0.25))
            pts = arc(start, direction(az, elev), length, gravity=0.15 + 0.35 * curv, count=6,
                      wobble=0.12 * length, rng=rng)
            shoots = []
            for k in range(int(rng.uniform(2, 5))):
                f = 0.35 + 0.6 * (k + rng.uniform(0, 0.6)) / 4
                anchor = resample(pts, f)
                along = tangent(pts, f)
                side = along.cross(UP)
                side = side.normalized() if side.length > 1e-4 else horizontal(az + 1.5)
                heading = (along * 0.7 + side * rng.choice((-1, 1)) * 0.6 + UP * rng.uniform(0.1, 0.5)).normalized()
                shoot_len = length * rng.uniform(0.35, 0.55) * (1.1 - 0.5 * f)
                shoots.append((f, arc(anchor, heading, shoot_len, gravity=0.2 + 0.5 * curv, count=4, rng=rng)))
            limbs.append({"t": t, "pts": pts, "length": length, "shoots": shoots, "seed": rng.randrange(1 << 30)})
        return limbs

    def _bend(self, z):
        return 0.3 * smoothstep(self.height * 0.3, self.height, z)

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        detail = (dict(trunk=10, limb=6, segs=14, root=5, shoot=4, spacing=0.22),
                  dict(trunk=7, limb=4, segs=9, root=4, shoot=3, spacing=0.5),
                  dict(trunk=5, limb=3, segs=6, root=0, shoot=0, spacing=0.62))[lod]
        h = self.height
        radii = [self._trunk_radius(max(p.z, 0.0) / h) for p in self.trunk_pts]
        radii[-1] = 0.03
        wood.tube(self.trunk_pts, radii, [self._bend(p.z) for p in self.trunk_pts], detail["trunk"], tile_len=1.4,
                  segments=detail["segs"], apex=True,
                  profile=lambda t, a: 1.0 + 0.12 * max(0.0, 1 - t / 0.1) * cos(a * 4.0 + 1.0))
        for az, reach in self.roots[: detail["root"] and 5]:
            start = Vector((0, 0, 0.3)) + horizontal(az) * self.base_radius * 0.5
            pts = arc(start, (horizontal(az) - UP * 0.55).normalized(), reach * h * 0.08, gravity=-0.25, count=4)
            r = self.base_radius
            wood.tube(pts, [r * 0.5, r * 0.4, r * 0.28, r * 0.16, 0.02], [0.0] * 5, detail["root"], tile_len=0.8,
                      segments=3, apex=True)
        # Leader tuft keeps the apex leafy.
        self._tufts(canopy, Random(int(h * 1000)), self.trunk_pts[-5:], self._bend(h * 0.7), lod, detail, apex=True)
        for limb in self.limbs:
            rng = Random(limb["seed"])
            pts = limb["pts"]
            b0 = self._bend(pts[0].z)
            r0 = max(0.03, self._trunk_radius(limb["t"]) * rng.uniform(0.32, 0.45))
            n = len(pts)
            wood.tube(pts, [lerp(r0, 0.018, i / (n - 1)) for i in range(n)], [lerp(b0, 0.7, i / (n - 1)) for i in range(n)],
                      detail["limb"], tile_len=1.0, segments=(5, 3, 2)[lod], apex=True)
            self._tufts(canopy, rng, pts, b0, lod, detail)
            for f, shoot in limb["shoots"]:
                if lod == 2 and f < 0.6:
                    continue
                sb = lerp(b0, 0.7, f)
                if detail["shoot"]:
                    canopy.tube(shoot, [0.016, 0.012, 0.009, 0.007, 0.004], [lerp(sb, 1.0, i / 4) for i in range(5)],
                                detail["shoot"], uv_box=self.atlas.tiles["twig"].box, segments=(3, 2, 1)[lod], apex=True)
                self._tufts(canopy, rng, shoot, sb, lod, detail, tip=True)
        return wood, canopy

    def _tufts(self, canopy, rng, pts, bend0, lod, detail, tip=False, apex=False):
        """Spur-shoot leaf tufts every `spacing` metres along an axis, plus a shoot spray at the tip."""
        length = sum((b - a).length for a, b in zip(pts, pts[1:]))
        count = max(1, int(length / detail["spacing"]))
        start = 0.25 if not tip else 0.1
        age = self.shape["leaf_age"]
        centre = Vector((0.0, 0.0, self.height * 0.62))
        for k in range(count):
            f = start + (1 - start) * (k + rng.uniform(0.2, 0.8)) / count
            anchor = resample(pts, f)
            along = tangent(pts, f)
            out = anchor - centre
            out = out.normalized() if out.length > 1e-3 else UP.copy()
            heading = (out * 0.5 + UP * 0.5 + Vector((rng.uniform(-.4, .4), rng.uniform(-.4, .4), 0))).normalized()
            if lod == 0:
                tile = self.atlas.tiles[age_tile(rng, age, ("spur_young", "spur_mature", "spur_mature2", "spur_old"))]
                size = rng.uniform(0.32, 0.42)
            else:
                tile = self.atlas.tiles["cluster_a" if k % 2 else "cluster_b"]
                size = rng.uniform(0.75, 0.95) * (1.0 if lod == 1 else 1.7)
            side = heading.cross(along)
            side = side if side.length > 1e-3 else heading.cross(Vector((1, 0, 0)))
            canopy.card(anchor - heading * 0.03, heading, side, size, size * tile.aspect, tile,
                        bend=(lerp(bend0, 1.0, f * 0.8), 1.0), droop=0.25 + 0.4 * self.shape["curvature"],
                        twist=rng.uniform(-0.5, 0.5), cup=0.15, outward=centre, soft=0.5, rows=1 if lod == 2 else 2,
                        face=(out + UP * 0.5).normalized())
        if (tip or apex) and lod < 2:
            end = pts[-1]
            heading = (tangent(pts, 1.0) + UP * 0.3).normalized()
            tile = self.atlas.tiles["shoot_a" if rng.random() < 0.5 else "shoot_b"]
            size = rng.uniform(0.7, 0.9) * (1.0 if lod == 0 else 1.3)
            side = heading.cross(UP)
            canopy.card(end - heading * size * 0.35, heading, side if side.length > 1e-3 else Vector((1, 0, 0)), size,
                        size * tile.aspect, tile, bend=(0.8, 1.0), droop=0.3, twist=rng.uniform(-0.4, 0.4),
                        outward=centre, soft=0.5, rows=2, face=UP)
