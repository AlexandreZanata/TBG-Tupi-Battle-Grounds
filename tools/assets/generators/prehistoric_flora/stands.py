"""Far stands: whole groves as crossed tree sprites on one shared atlas (Seamless Frontier).

A stand is an HLOD-like stand-in for many plants seen beyond the plant LOD chains: each tree
is three crossed, closed cutout cards carrying a painted whole-tree sprite, shrubs are two
crossed cards, and every card's normals bend outward from its crown so the grove shades as
a volume. All stand families paint the same atlas (fixed seed, no tint), so the published
PNGs are byte-identical and the client can share one texture. Rigid (no sway); the canopy
material is labelled `main_trunk,foliage` so it never fades near the camera. One LOD under
1000 triangles.

Families: `standbroadleaf` (Ginkgoites-like broadleaf canopy clump with an understorey
fringe), `standconifer` (Pityophyllum-like conifer stand; `snow` swaps in snow-loaded
sprites) and `standdeadwood` (dead grey snags; `char` swaps in charred ones).
"""

from math import cos, pi, sin, tau
from random import Random
from types import SimpleNamespace

from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh

SPEC = {
    "wind": "rigid",
    "atlas_px": 1024,
    "lods": 1,
    "canopy_parts": ("main_trunk", "foliage"),
}
ATLAS_SEED = 690101
BARK = (0.20, 0.16, 0.12)
LEAF = ((0.07, 0.11, 0.04), (0.15, 0.22, 0.08), (0.30, 0.38, 0.14))
NEEDLE = ((0.04, 0.08, 0.05), (0.09, 0.15, 0.08), (0.17, 0.24, 0.12))
DRY = ((0.16, 0.14, 0.08), (0.30, 0.26, 0.14), (0.50, 0.43, 0.25))
SNOW = ((0.62, 0.68, 0.78), (0.90, 0.92, 0.95))
DEAD = ((0.26, 0.24, 0.22), (0.56, 0.53, 0.49))
BURNT = ((0.035, 0.03, 0.03), (0.14, 0.12, 0.11))
SINK_M = 0.5


def _lit(palette, light):
    """Pick along a dark-mid-light palette by a 0..1 light amount."""
    light = min(max(light, 0.0), 1.0)
    if light < 0.5:
        return fr.mix(palette[0], palette[1], light * 2.0)
    return fr.mix(palette[1], palette[2], (light - 0.5) * 2.0)


def _clumps(c, rng, centre, rx, ry, count, palette, leaf_r, top_light=0.45, flat=0.0):
    """A crown of leaf clumps: each clump is dark below and lit above, the crown lit on top."""
    cx, cy = centre
    spots = []
    for _ in range(count):
        a, r = rng.uniform(0, tau), rng.random() ** 0.6
        y = sin(a) * r
        if flat and y > 1.0 - flat:
            y = 1.0 - flat + (y - 1.0 + flat) * 0.3
        spots.append((cx + cos(a) * r * rx, cy + y * ry))
    # Back clumps first (lower in the crown), lit clumps last.
    spots.sort(key=lambda p: p[1] + rng.uniform(-0.3, 0.3) * ry)
    for sx, sy in spots:
        height = (sy - (cy - ry)) / (2.0 * ry)
        side = (sx - cx) / max(rx, 1e-6)
        clump = leaf_r * rng.uniform(2.4, 3.4)
        for k in range(14):
            a, r = rng.uniform(0, tau), rng.random() ** 0.7 * clump
            px, py = sx + cos(a) * r, sy + sin(a) * r * 0.8
            local = 0.5 + 0.5 * sin(a) * r / clump
            light = 0.12 + top_light * height + 0.35 * local - 0.12 * side + rng.uniform(-0.08, 0.08)
            col = fr.shade(_lit(palette, light), rng.uniform(0.92, 1.08))
            c.disc((px, py), leaf_r * rng.uniform(0.7, 1.2), leaf_r * rng.uniform(0.55, 0.9), rng.uniform(0, pi), col,
                   relief=0.02, rough=0.7)


def _limbs(c, rng, base, angle, length, width, color, depth):
    """Recursive bare limbs (strokes) for trunks, forks and snags."""
    tip = (base[0] + cos(angle) * length, base[1] + sin(angle) * length)
    c.stroke(base, tip, width, width * 0.62, color, relief=0.02, rough=0.85)
    if depth <= 0:
        return
    for k in range(rng.randint(1, 2)):
        t = rng.uniform(0.45, 0.9)
        p = (base[0] + cos(angle) * length * t, base[1] + sin(angle) * length * t)
        side = 1 if (k + depth) % 2 else -1
        _limbs(c, rng, p, angle + side * rng.uniform(0.35, 0.8), length * rng.uniform(0.38, 0.55), width * 0.55,
               color, depth - 1)


def _broadleaf(c, rng, tile, form):
    u0, v0, u1, v1 = tile.box
    w, l = u1 - u0, v1 - v0
    uc = (u0 + u1) * 0.5
    crown_y, rx, ry, flat = form
    base = (uc, v0 + 0.003)
    lean = rng.uniform(-0.06, 0.06)
    _limbs(c, rng, base, pi / 2 + lean, l * crown_y, w * 0.035, BARK, 0)
    for k in range(4):
        a = pi / 2 + (k - 1.5) * 0.45 + rng.uniform(-0.15, 0.15)
        start = (uc + lean * l * crown_y * 0.6, v0 + l * crown_y * rng.uniform(0.55, 0.8))
        _limbs(c, rng, start, a, l * ry * rng.uniform(0.7, 1.0), w * 0.02, BARK, 1)
    centre = (uc + lean * l * crown_y, v0 + l * (crown_y + ry * 0.75))
    # A shaded inner mass first, so the crown reads as a solid volume with lit clumps on it.
    for k in range(16):
        a, r = rng.uniform(0, tau), rng.random() ** 0.5 * 0.62
        c.disc((centre[0] + cos(a) * r * w * rx, centre[1] + sin(a) * r * l * ry), w * rx * rng.uniform(0.3, 0.42),
               l * ry * rng.uniform(0.28, 0.4), rng.uniform(0, pi), fr.shade(LEAF[0], rng.uniform(0.85, 1.1)),
               relief=0.01, rough=0.75)
    _clumps(c, rng, centre, w * rx, l * ry, 58, LEAF, w * 0.04, flat=flat)


def _shrub(c, rng, tile, palette, snow):
    u0, v0, u1, v1 = tile.box
    w, l = u1 - u0, v1 - v0
    uc = (u0 + u1) * 0.5
    for k in range(5):
        _limbs(c, rng, (uc + (k - 2) * w * 0.06, v0 + 0.003), pi / 2 + (k - 2) * 0.3, l * 0.35, w * 0.012, BARK, 1)
    _clumps(c, rng, (uc, v0 + l * 0.44), w * 0.44, l * 0.36, 22, palette, w * 0.03, top_light=0.35)
    if snow:
        for _ in range(26):
            a = rng.uniform(0.15 * pi, 0.85 * pi)
            r = rng.uniform(0.5, 0.95)
            p = (uc + cos(a) * r * w * 0.4, v0 + l * 0.44 + sin(a) * r * l * 0.36)
            c.disc(p, w * rng.uniform(0.03, 0.05), l * rng.uniform(0.012, 0.02), rng.uniform(-0.2, 0.2),
                   fr.mix(SNOW[0], SNOW[1], rng.uniform(0.3, 1.0)), relief=0.03, rough=0.55)


def _conifer(c, rng, tile, snow, slender):
    u0, v0, u1, v1 = tile.box
    w, l = u1 - u0, v1 - v0
    uc = (u0 + u1) * 0.5
    c.stroke((uc, v0 + 0.003), (uc, v1 - l * 0.02), w * 0.035, w * 0.008, BARK, relief=0.02, rough=0.85)
    tiers = rng.randint(15, 19)
    for i in range(tiers):
        t = 0.1 + 0.87 * i / (tiers - 1) + rng.uniform(-0.01, 0.01)
        half = w * 0.47 * (1.0 - t) ** slender * rng.uniform(0.85, 1.08) + w * 0.04
        y = v0 + l * t
        for side in (-1, 1):
            steps = max(2, int(half / (w * 0.045)))
            for j in range(steps):
                f = (j + 1) / steps
                x = uc + side * half * f
                droop = -l * 0.018 * f ** 1.6
                light = 0.15 + 0.5 * t + 0.25 * f - 0.15 * side + rng.uniform(-0.08, 0.08)
                c.disc((x, y + droop), w * 0.075 * (1.0 - 0.35 * f), l * 0.011, side * -0.3 * f,
                       fr.shade(_lit(NEEDLE, light), rng.uniform(0.9, 1.1)), relief=0.02, rough=0.72)
                if snow and rng.random() < 0.6 and f < 0.85:
                    c.disc((x - side * w * 0.01, y + droop + l * 0.007), w * 0.05 * (1.0 - 0.3 * f), l * 0.0045,
                           side * -0.25 * f, fr.mix(SNOW[0], SNOW[1], 0.2 + 0.6 * light), relief=0.03, rough=0.55)
    if snow:
        c.disc((uc, v1 - l * 0.035), w * 0.05, l * 0.012, 0.0, SNOW[1], relief=0.03, rough=0.55)


def _snag(c, rng, tile, palette):
    u0, v0, u1, v1 = tile.box
    w, l = u1 - u0, v1 - v0
    uc = (u0 + u1) * 0.5
    top = l * rng.uniform(0.82, 0.9)
    c.stroke((uc, v0 + 0.003), (uc + w * 0.03, v0 + top), w * 0.1, w * 0.03, palette[0], relief=0.03, rough=0.88)
    c.stroke((uc - w * 0.015, v0 + 0.003), (uc + w * 0.02, v0 + top * 0.9), w * 0.05, w * 0.016, palette[1],
             relief=0.035, rough=0.8)
    for k in range(rng.randint(5, 7)):
        t = rng.uniform(0.35, 0.92)
        side = 1 if k % 2 else -1
        p = (uc + w * 0.03 * t, v0 + top * t)
        _limbs(c, rng, p, pi / 2 + side * rng.uniform(0.55, 1.05), l * rng.uniform(0.15, 0.24) * (1.15 - t),
               w * 0.045, fr.mix(palette[0], palette[1], rng.uniform(0.2, 0.6)), 2)


def paint_atlas(shape):
    """The shared stand atlas; every stand family returns the same maps."""
    atlas = Atlas(SPEC["atlas_px"], ATLAS_SEED)
    c = atlas.canvas
    rng = Random(ATLAS_SEED)
    forms = ((0.3, 0.42, 0.32, 0.0), (0.28, 0.38, 0.38, 0.0), (0.36, 0.46, 0.26, 0.5))
    for k, form in enumerate(forms):
        tile = atlas.tile(f"broadleaf_{k}", k * 0.25, 0.5, (k + 1) * 0.25, 1.0)
        with c.clipped(tile.box):
            _broadleaf(c, rng, tile, form)
    for k, (name, palette, snow) in enumerate((("shrub_green", LEAF, False), ("shrub_dry", DRY, False),
                                               ("shrub_snow", NEEDLE, True))):
        tile = atlas.tile(name, 0.75, 0.5 + k / 6, 1.0, 0.5 + (k + 1) / 6)
        with c.clipped(tile.box):
            _shrub(c, rng, tile, palette, snow)
    for k in range(6):
        tile = atlas.tile(f"{'snowfir' if k >= 3 else 'conifer'}_{k % 3}", k * 0.125, 0.0, (k + 1) * 0.125, 0.5)
        with c.clipped(tile.box):
            _conifer(c, rng, tile, k >= 3, (0.8, 1.0, 1.25)[k % 3])
    for k, (name, palette) in enumerate((("dead_0", DEAD), ("burnt_0", BURNT))):
        tile = atlas.tile(name, 0.75 + k * 0.125, 0.0, 0.875 + k * 0.125, 0.5)
        with c.clipped(tile.box):
            _snag(c, rng, tile, palette)
    return atlas.finish((1.0, 1.0, 1.0), normal_strength=90.0), atlas


def _scatter(rng, count, radius, spacing, centre_bias):
    """Dart-throwing positions in a disc, denser toward the centre."""
    points = []
    for _ in range(count * 40):
        if len(points) >= count:
            break
        a, r = rng.uniform(0, tau), radius * rng.random() ** centre_bias
        x, y = cos(a) * r, sin(a) * r
        if all((x - px) ** 2 + (y - py) ** 2 >= spacing ** 2 for px, py, _ in points):
            points.append((x, y, r / radius))
    return points


KINDS = {
    # radius and spacing per metre of stand height, tree count, height spread, shrub count
    "broadleaf": {"radius": 0.75, "spacing": 0.3, "trees": 11, "heights": (0.8, 1.05), "fall": 0.35, "shrubs": 8,
                  "cards": 3, "rows": 2},
    "conifer": {"radius": 0.55, "spacing": 0.17, "trees": 14, "heights": (0.6, 1.05), "fall": 0.25, "shrubs": 6,
                "cards": 3, "rows": 2},
    "deadwood": {"radius": 0.75, "spacing": 0.16, "trees": 15, "heights": (0.55, 1.0), "fall": 0.2, "shrubs": 8,
                 "cards": 2, "rows": 2},
}


class StandPlant:
    def __init__(self, shape, seed, atlas, kind):
        rng = Random(seed)
        form = KINDS[kind]
        self.atlas = atlas
        self.height = shape["height_m"]
        h = self.height
        radius = h * form["radius"] * shape["width_scale"]
        count = max(3, round(form["trees"] * shape["density"]))
        self.trees = []
        for x, y, r in _scatter(rng, count, radius, h * form["spacing"], 0.8):
            tall = h * rng.uniform(*form["heights"]) * (1.0 - form["fall"] * r)
            self.trees.append((x, y, tall, self._tree_tile(kind, shape, rng), rng.uniform(0, tau), form["cards"]))
        for k in range(max(2, round(form["shrubs"] * shape["density"]))):
            a = k / form["shrubs"] * tau + rng.uniform(-0.3, 0.3)
            r = radius * rng.uniform(0.55, 1.05)
            tall = h * rng.uniform(0.16, 0.26)
            self.trees.append((cos(a) * r, sin(a) * r, tall, self._shrub_tile(kind, shape), rng.uniform(0, tau), 2))
        self.rows = form["rows"]
        self.trunk = (0.0, 0.0)

    @staticmethod
    def _tree_tile(kind, shape, rng):
        if kind == "broadleaf":
            return f"broadleaf_{rng.choice((0, 0, 1, 2))}"
        if kind == "conifer":
            return f"{'snowfir' if rng.random() < shape['snow'] * 1.2 else 'conifer'}_{rng.randrange(3)}"
        return "burnt_0" if rng.random() < shape["char"] else "dead_0"

    @staticmethod
    def _shrub_tile(kind, shape):
        if shape["snow"] >= 0.4:
            return "shrub_snow"
        return "shrub_green" if kind == "broadleaf" or (kind == "conifer" and shape["dry"] < 0.5) else "shrub_dry"

    def mesh(self, lod):
        canopy = PlantMesh()
        for x, y, tall, name, yaw, cards in self.trees:
            tile = self.atlas.tiles[name]
            length = tall + SINK_M
            stretch = 1.4 if name.startswith(("conifer", "snowfir")) else 1.0
            for k in range(cards):
                a = yaw + k * pi / cards
                canopy.card((x, y, -SINK_M), (0.0, 0.0, 1.0), (cos(a), sin(a), 0.0), length,
                            length * tile.aspect * stretch, tile,
                            bend=(0.0, 0.0), flutter=(0.0, 0.0), thick=0.01, outward=(x, y, tall * 0.5), soft=0.6,
                            rows=self.rows if cards > 2 or tall > 6.0 else 1)
        return None, canopy


def _family(kind):
    def plant(shape, seed, atlas):
        return StandPlant(shape, seed, atlas, kind)
    return SimpleNamespace(SPEC=SPEC, FAMILY_SEED=ATLAS_SEED, paint_foliage=paint_atlas, paint_bark=None, Plant=plant)


broadleaf = _family("broadleaf")
conifer = _family("conifer")
deadwood = _family("deadwood")
