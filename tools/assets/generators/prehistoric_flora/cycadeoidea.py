"""Cycadeoidea: squat, barrel-trunked bennettitalean of dry plains and desert margins (Seamless Frontier).

Interpretation (Cycadeoidea, Bennettitales, Jurassic-Cretaceous): a short, swollen, almost
globose trunk armoured with the rhombic bases of shed leaves, its sides studded with small
round bisporangiate cones sunk among the leaf bases; a tight rosette of stiff, once-pinnate
leaves (Ptilophyllum-type, narrow close-set pinnae) crowns the dome. Plants of dry ground
keep a skirt of withered leaves and may raise one or two offset barrels at the base.
`dry` sun-bleaches the crown and lengthens the skirt; `snow` and `char` are ignored by the
arid habitat but still tint the leaves. Wind class `cycad`.
"""

from math import cos, pi, sin, tau
from random import Random

from mathutils import Vector

from . import fronds as fr
from .atlas import Atlas
from .barks import leaf_base_armor
from .geometry import PlantMesh
from .growth import UP, direction, horizontal, lerp, safe_droop

SPEC = {
    "wind": "cycad",
    "atlas_px": 1024,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk"),
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 670707
PALETTE = {"young": ((0.34, 0.42, 0.20), (0.48, 0.55, 0.28)),
           "mature": ((0.20, 0.29, 0.14), (0.33, 0.41, 0.20)),
           "glaucous": ((0.27, 0.34, 0.24), (0.42, 0.48, 0.34)),
           "dead": ((0.42, 0.34, 0.22), (0.62, 0.52, 0.34))}
ARID = {"young": ((0.40, 0.44, 0.26), (0.58, 0.60, 0.38)),
        "mature": ((0.30, 0.34, 0.20), (0.46, 0.48, 0.30)),
        "glaucous": ((0.36, 0.40, 0.30), (0.54, 0.56, 0.42)),
        "dead": ((0.52, 0.44, 0.30), (0.74, 0.64, 0.46))}
LEAVES = ("leaf_young", "leaf_mature", "leaf_glaucous")


def _palette(shape, key):
    return tuple(fr.mix(a, b, shape["dry"]) for a, b in zip(PALETTE[key], ARID[key]))


def _leaf(c, rng, tile, palette, wither=0.0):
    """Stiff pinnate leaf: a stout rachis with narrow, close-set, slightly upcurved pinnae."""
    bx, by = tile.base
    col0, col1 = palette

    def colors(rng, t):
        if wither and t > 1.0 - wither:
            return fr.mix(col0, (0.46, 0.36, 0.22), 0.7), fr.mix(col1, (0.62, 0.50, 0.32), 0.7)
        return col0, col1

    pinna = fr.blade_pinna(fr.linear(tip=0.25, base=0.6), 0.11, colors, veins=fr.parallel_veins(3), rough=0.5)
    # Pinna length as a fraction of the leaf, kept inside the tile: lateral reach = extent * sin(insert).
    reach = tile.width * 0.47 / (tile.length * 0.97 * sin(0.95))

    def extent(t):
        return reach * min(1.0, 0.3 + t / 0.2) * (1.0 - 0.7 * max(0.0, (t - 0.6) / 0.4) ** 1.4) + 0.01

    fr.pinnate(c, rng, (bx, by + 0.003), pi / 2 + rng.uniform(-0.02, 0.02), tile.length * 0.97, tile.width * 0.035,
               pinna, 21, extent, insert=0.95, bend=rng.uniform(-0.04, 0.04), rachis_color=fr.shade(col0, 0.75),
               start=0.14, alternate=0.3)


def paint_foliage(shape):
    atlas = Atlas(1024, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    specs = (("leaf_young", "young", 0.0), ("leaf_mature", "mature", 0.05), ("leaf_glaucous", "glaucous", 0.1),
             ("leaf_dead", "dead", 0.0))
    for k, (name, key, wither) in enumerate(specs):
        tile = atlas.tile(name, 0.25 * k, 0.0, 0.25 * (k + 1), 1.0)
        with c.clipped(tile.box):
            _leaf(c, rng, tile, _palette(shape, key), wither)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=110.0), atlas


def paint_bark(shape, size=512):
    tint = (0.6 + 0.4 * shape["tint_r"], 0.6 + 0.4 * shape["tint_g"], 0.6 + 0.4 * shape["tint_b"])
    dry = shape["dry"]
    base = fr.mix((0.36, 0.28, 0.19), (0.50, 0.42, 0.30), dry)
    scar = fr.mix((0.56, 0.48, 0.34), (0.70, 0.62, 0.48), dry)
    return leaf_base_armor(FAMILY_SEED + 5, size, base, scar, rows=9, tint=tint, fibre=0.25)


class Plant:
    """Barrel trunk (plus offsets) with embedded cones and a stiff leaf rosette per crown."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.barrels = []
        stem_h = h * rng.uniform(0.42, 0.52)
        self.barrels.append(self._barrel(rng, Vector((0, 0, 0)), stem_h, stem_h * 0.5 * (0.85 + 0.3 * w), 1.0))
        for k in range(rng.choice((0, 1, 1, 2))):
            az = rng.uniform(0, tau)
            scale = rng.uniform(0.35, 0.55)
            r_main = self.barrels[0]["r"]
            base = horizontal(az) * r_main * (1.0 + 0.55 * scale)
            self.barrels.append(self._barrel(rng, base, stem_h * scale, stem_h * 0.5 * scale * 1.1, scale))
        self.trunk = (self.barrels[0]["r"], stem_h)

    def _barrel(self, rng, base, height, radius, scale):
        h, curv = self.height, self.shape["curvature"]
        top = base + UP * height
        count = int(24 * (0.75 + 0.45 * self.shape["density"]) * (scale ** 0.5))
        leaves = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.2, 0.2)
            flush = i / count
            leaves.append({"az": az, "elev": lerp(0.35, 1.3, flush ** 0.9) + rng.uniform(-0.08, 0.08), "flush": flush,
                           "length": (h - height) * scale ** 0.3 * lerp(1.35, 0.8, flush) * rng.uniform(0.9, 1.08),
                           "droop": (0.5 - 0.35 * flush) * (0.5 + 0.8 * curv), "roll": rng.uniform(-0.2, 0.2),
                           "tile": LEAVES[0] if flush > 0.82 else LEAVES[1 + (rng.random() < 0.35)]})
        skirt = []
        for k in range(int((3 + 6 * self.shape["dry"]) * scale)):
            skirt.append({"az": rng.uniform(0, tau), "z": rng.uniform(0.55, 0.85), "length": (h - height) * rng.uniform(0.6, 0.9),
                          "droop": rng.uniform(0.2, 0.5)})
        cones = []
        for k in range(int(rng.uniform(4, 8) * scale + 0.5)):
            cones.append({"az": rng.uniform(0, tau), "t": rng.uniform(0.25, 0.75), "r": radius * rng.uniform(0.13, 0.18)})
        return {"base": base, "height": height, "r": radius, "leaves": leaves, "skirt": skirt, "cones": cones,
                "top": top}

    def _profile(self, t):
        """Barrel outline: a flared foot, a swollen belly and a domed crown."""
        return 0.82 + 0.28 * sin(pi * min(1.0, t * 0.9 + 0.12)) - 0.45 * max(0.0, (t - 0.8) / 0.2) ** 2

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides, rows = (14, 10, 7)[lod], (5, 3, 2)[lod]
        keep = (1.0, 0.6, 0.38)[lod]
        for b in self.barrels:
            n = (9, 6, 5)[lod]
            pts = [b["base"] + UP * (-0.12 + (b["height"] + 0.12) * j / (n - 1)) for j in range(n)]
            radii = [b["r"] * self._profile(j / (n - 1)) for j in range(n)]
            wood.tube(pts, radii, [0.0] * n, sides, tile_len=b["r"] * 3.0, segments=(10, 6, 4)[lod], cap=True,
                      profile=lambda t, a: 1.0 + 0.035 * cos(a * 9.0 + t * 5.0))
            if lod < 2:
                for cone in b["cones"]:
                    self._cone(wood, b, cone, lod)
            top = b["top"] - UP * b["r"] * 0.06
            for i, leaf in enumerate(b["leaves"]):
                if int((i + 1) * keep) == int(i * keep):
                    continue
                self._leaf(canopy, leaf, top, b["r"], rows, lod)
            for i, dead in enumerate(b["skirt"]):
                if int((i + 1) * keep) == int(i * keep):
                    continue
                self._dead(canopy, dead, b, lod)
        return wood, canopy

    def _cone(self, wood, b, cone, lod):
        t = cone["t"]
        out = horizontal(cone["az"])
        surface = b["base"] + UP * (b["height"] * t) + out * b["r"] * self._profile(t) * 0.92
        tip = surface + out * cone["r"] * 1.4
        r = cone["r"]
        wood.tube([surface - out * r * 0.3, surface + out * r * 0.6, tip], [r, r * 0.95, r * 0.45], [0.0] * 3,
                  (8, 6)[lod], segments=2, apex=True, cap=True)

    def _leaf(self, canopy, leaf, top, stem_r, rows, lod):
        tile = self.atlas.tiles[leaf["tile"]]
        d = direction(leaf["az"], leaf["elev"])
        origin = top + horizontal(leaf["az"]) * stem_r * (0.25 + 0.25 * (1 - leaf["flush"]))
        length = leaf["length"]
        half = length * tile.aspect * (1.25 if lod == 2 else 1.0)
        droop = safe_droop(origin.z, leaf["elev"], length, leaf["droop"])
        canopy.card(origin, d, horizontal(leaf["az"] + pi / 2), length, half, tile, bend=(0.05, 0.8),
                    flutter=(0.0, 0.6), droop=droop, cup=0.3, twist=leaf["roll"], outward=top - UP * 0.3, soft=0.3,
                    rows=rows, thick=0.003, face=UP)

    def _dead(self, canopy, dead, b, lod):
        """A withered leaf hanging down the barrel's shoulder."""
        tile = self.atlas.tiles["leaf_dead"]
        out = horizontal(dead["az"])
        origin = b["base"] + UP * b["height"] * dead["z"] + out * b["r"] * 0.95
        d = (out * 0.6 - UP * 0.75).normalized()
        length = min(dead["length"], max(origin.z - 0.03, 0.05) / -d.z)
        canopy.card(origin, d, horizontal(dead["az"] + pi / 2), length, length * tile.aspect, tile, bend=(0.0, 0.2),
                    flutter=(0.0, 0.2), droop=0.0, cup=0.2, rows=max(1, (3, 2, 1)[lod]), thick=0.003,
                    face=out)
