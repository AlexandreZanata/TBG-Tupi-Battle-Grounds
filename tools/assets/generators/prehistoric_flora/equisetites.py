"""Equisetites: giant Mesozoic horsetails, segmented stems in riverbank clumps.

Interpretation (catch-all genus for large Mesozoic horsetails, stems up to ~25 cm wide in
E. arenaceus; heights poorly constrained): a clump of ribbed, jointed stems rising from a
rhizome. Each node carries a dark, toothed sheath of fused reduced leaves that flares
slightly; some stems bear whorls of slender drooping branchlets at the upper nodes, others
end in a blunt cone (strobilus) of hexagonal sporangiophore shields.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, arc, direction, horizontal, lerp, resample, tangent
from .textures import bark_maps

SPEC = {
    "wind": "horsetail",
    "atlas_px": 512,
    "bark_px": 512,
    "lods": 3,
    "wood_parts": ("main_trunk",),
    "canopy_parts": ("secondary_branches", "foliage"),
}
FAMILY_SEED = 470707
STEM_BOX = (0.0, 0.0, 1.0, 0.76)
CONE_BOX = (0.0, 0.8, 1.0, 1.0)
SHEATH = 0.2


def paint_bark(shape, size=512):
    """One internode per repeat: fine ribs, a pale collar and a dark toothed node sheath on top;
    the upper strip holds the cone's hexagonal shields."""
    rng = np.random.default_rng(FAMILY_SEED + 1)
    y, x = np.mgrid[0:size, 0:size] / size
    stem_v = np.clip(y / STEM_BOX[3], 0, 1)
    ribs = 0.5 + 0.5 * np.cos(x * 14 * tau)
    noise = cv.fbm(rng, size, 12, octaves=3, stretch=3.0)
    sheath_start = 1.0 - SHEATH
    teeth = sheath_start + SHEATH * 0.55 + 0.4 * SHEATH * np.abs(((x * 14) % 1.0) - 0.5) * 2
    in_sheath = (stem_v > sheath_start) & (stem_v < teeth)
    collar = np.exp(-((stem_v - sheath_start + 0.03) / 0.03) ** 2)
    green = np.asarray((0.36, 0.43, 0.22), np.float32)
    olive = np.asarray((0.45, 0.47, 0.26), np.float32)
    dark = np.asarray((0.14, 0.11, 0.08), np.float32)
    t = (stem_v * 0.6 + noise * 0.4)[..., None]
    rgb = (green * (1 - t) + olive * t) * (0.72 + 0.35 * ribs[..., None])
    rgb = rgb + 0.12 * collar[..., None]
    rgb = np.where(in_sheath[..., None], dark * (0.8 + 0.4 * ribs[..., None]), rgb)
    height = 0.35 * ribs + 0.25 * in_sheath + 0.1 * noise
    rough = np.where(in_sheath, 0.5, 0.62 + 0.1 * noise)
    cone = y > CONE_BOX[1]
    cy = (y - CONE_BOX[1]) / (CONE_BOX[3] - CONE_BOX[1])
    p, q = x * 10 + cy * 4.0, x * 10 - cy * 4.0
    cell = np.minimum(np.abs(np.sin(p * pi)), np.abs(np.sin(q * pi)))
    shield = cv.smooth(np.clip(cell * 3.0, 0, 1))
    cone_col = np.asarray((0.42, 0.34, 0.20), np.float32) * (0.6 + 0.5 * shield[..., None])
    rgb = np.where(cone[..., None], cone_col, rgb)
    height = np.where(cone, 0.5 * shield, height)
    rough = np.where(cone, 0.7, rough)
    gap = (y > STEM_BOX[3]) & (y <= CONE_BOX[1])
    rgb = np.where(gap[..., None], dark, rgb)
    tint = (0.7 + 0.3 * shape["tint_r"], 0.7 + 0.3 * shape["tint_g"], 0.7 + 0.3 * shape["tint_b"])
    return bark_maps(height, rgb, rough, tint=tint, normal_strength=4.0, ao_floor=0.6)


def _branchlets(c, rng, tile, count, colors):
    """A node's whorl seen from the side: jointed branchlets radiating from the node, rising a
    little and drooping at the tips; those pointing at the viewer look foreshortened."""
    u0, v0, u1, v1 = tile.box
    node = ((u0 + u1) * 0.5, v1 - (v1 - v0) * 0.08)
    reach = (u1 - u0) * 0.47
    height = (v1 - v0) * 0.88
    spin = rng.uniform(0, tau)
    for k in range(count):
        phi = spin + tau * k / count + rng.uniform(-0.2, 0.2)
        span = reach * cos(phi) * rng.uniform(0.85, 1.0)
        rise = rng.uniform(0.05, 0.25)
        droop = rng.uniform(0.55, 0.9) * (0.6 + 0.4 * abs(cos(phi)))
        pts = [(node[0] + span * t, node[1] + height * (rise * t - droop * t * t)) for t in np.linspace(0, 1, 11)]
        col = fr.mix(colors[0], colors[1], 0.5 + 0.5 * sin(phi))
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            w = (u1 - u0) * 0.008 * (1 - 0.45 * i / 10)
            c.stroke(a, b, w, w, fr.mix(col, colors[1], i / 12), relief=0.012, rough=0.65)
            if i % 2 == 1 and i < 9:
                c.stroke((b[0], b[1] - w * 1.4), (b[0], b[1] + w * 1.4), w * 0.6, w * 0.6, (0.17, 0.14, 0.09),
                         relief=0.012)
    c.disc(node, (u1 - u0) * 0.014, (u1 - u0) * 0.02, 0.0, (0.16, 0.13, 0.09), relief=0.02)


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    young, mature, old = ((0.34, 0.42, 0.19), (0.46, 0.52, 0.25)), ((0.27, 0.35, 0.16), (0.40, 0.46, 0.22)), \
        ((0.38, 0.36, 0.19), (0.52, 0.44, 0.24))
    for name, box, count, colors in (("whorl_a", (0.0, 0.0, 0.5, 0.25), 14, mature),
                                     ("whorl_b", (0.5, 0.0, 1.0, 0.25), 11, young),
                                     ("whorl_old", (0.0, 0.25, 0.5, 0.5), 12, old),
                                     ("whorl_c", (0.5, 0.25, 1.0, 0.5), 16, mature)):
        tile = atlas.tile(name, *box)
        with c.clipped(tile.box):
            _branchlets(c, rng, tile, count, colors)
    tile = atlas.tile("shoot", 0.0, 0.5, 0.5, 1.0)
    with c.clipped(tile.box):
        bx, by = tile.base
        for k in range(5):
            x = bx + (k - 2) * tile.width * 0.16
            ln = tile.length * (0.9 - 0.12 * abs(k - 2))
            c.stroke((x, by), (x + (k - 2) * 0.01, by + ln), tile.width * 0.02, tile.width * 0.012, (0.36, 0.43, 0.22))
            for j in range(1, 8):
                yy = by + ln * j / 8
                c.stroke((x - 0.012, yy), (x + 0.012, yy), 0.004, 0.004, (0.15, 0.12, 0.08))
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=90.0), atlas


class Plant:
    """Clump of jointed stems; branched ones carry whorl cards, fertile ones end in a cone."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        density = shape["density"]
        count = int(11 * (0.6 + 0.5 * density))
        branched_share = min(0.9, max(0.1, density - 0.55))
        self.stems = []
        az = rng.uniform(0, tau)
        for k in range(count):
            az += 2.39996 + rng.uniform(-0.4, 0.4)
            dist = rng.uniform(0.0, 0.45) * h * 0.5 * w
            base = horizontal(az) * dist + Vector((0, 0, -0.12))
            tall = h * rng.uniform(0.45, 1.0) if k else h
            lean = direction(az, pi / 2 - rng.uniform(0.02, 0.14) - 0.25 * dist / max(h, 0.1))
            pts = arc(base, lean, tall + 0.12, gravity=0.08 * shape["curvature"], count=8, wobble=0.02 * h, rng=rng)
            radius = h * rng.uniform(0.010, 0.016) * (0.85 + 0.3 * w)
            internodes = max(4, int(tall / (0.11 + 0.06 * h)))
            branched = rng.random() < branched_share and tall > h * 0.5
            fertile = not branched and rng.random() < 0.35 + 0.5 * shape["leaf_age"]
            self.stems.append({"pts": pts, "radius": radius, "internodes": internodes, "branched": branched,
                               "fertile": fertile, "seed": rng.randrange(1 << 30), "tall": tall})
        # Every variant keeps a canopy: at least the two tallest stems carry branch whorls.
        tallest = sorted(self.stems, key=lambda s: -s["tall"])
        while sum(s["branched"] for s in self.stems) < 2:
            stem = next(s for s in tallest if not s["branched"])
            stem["branched"], stem["fertile"] = True, False
        self.shoots = [(rng.uniform(0, tau), rng.uniform(0.05, 0.3) * h * w, rng.uniform(0.12, 0.22) * h)
                       for _ in range(4)]
        main = self.stems[0]
        self.trunk = (main["radius"], main["tall"])

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides = (6, 4, 3)[lod]
        for stem in self.stems:
            if lod == 2 and stem["tall"] < self.height * 0.6 and not stem["branched"]:
                continue
            self._stem(wood, canopy, stem, sides, lod)
        if lod == 0:
            tile = self.atlas.tiles["shoot"]
            for az, dist, tall in self.shoots:
                base = horizontal(az) * dist - UP * 0.03
                canopy.card(base, UP, horizontal(az + pi / 2), tall, tall * tile.aspect, tile, bend=(0.0, 0.4),
                            flutter=(0.0, 0.5), rows=2, thick=0.002, face=horizontal(az))
        return wood, canopy

    @staticmethod
    def _rings(stem, lod):
        """Ring positions (path fraction, radius scale, V pair): sheath flare under every node,
        texture V restarting just above it so each internode shows one painted repeat."""
        n = stem["internodes"]
        weights = [0.65 + 0.7 * sin(pi * (i + 0.5) / n) for i in range(n)]
        total = sum(weights)
        marks = [0.0]
        for wgt in weights:
            marks.append(marks[-1] + wgt / total)
        step = 0.008 / (stem["tall"] + 0.12)
        rings = [(0.0, 1.0, (0.0, 0.0))]
        for i in range(n):
            f0, f1 = marks[i], marks[i + 1]
            more = i < n - 1
            if lod == 0:
                rings.append((f1 - (f1 - f0) * SHEATH, 1.0, (1.0 - SHEATH, 1.0 - SHEATH)))
            if lod < 2:
                rings.append((f1, 1.12 if lod == 0 else 1.08, (1.0, 1.0)))
                if more:
                    rings.append((f1 + step, 1.0, (1.0, 0.0)))
            else:
                rings.append((f1, 1.0, (1.0, 0.0)))
        return rings, marks[1:]

    def _stem(self, wood, canopy, stem, sides, lod):
        rng = Random(stem["seed"])
        pts, r = stem["pts"], stem["radius"]
        rings, nodes = self._rings(stem, lod)
        centres = [resample(pts, f) for f, _, _ in rings]
        radii = [r * lerp(1.0, 0.55, f) * scale for f, scale, _ in rings]
        bends = [max(0.0, c.z / max(stem["tall"], 0.1)) ** 1.6 for c in centres]
        vpairs = [pair for _, _, pair in rings]
        if stem["fertile"]:
            wood.sweep(centres, radii, bends, vpairs, sides, STEM_BOX, apex=False, cap=True)
            self._cone(wood, stem, pts, r * 0.55, sides, bends[-1])
        else:
            centres.append(centres[-1] + tangent(pts, 1.0) * r * 3.0)
            radii.append(r * 0.3)
            bends.append(1.0)
            vpairs.append((1.0, 1.0))
            wood.sweep(centres, radii, bends, vpairs, sides, STEM_BOX, apex=True, cap=True)
        if stem["branched"]:
            self._whorls(canopy, rng, stem, pts, nodes, lod)

    @staticmethod
    def _cone(wood, stem, pts, r, sides, bend):
        tip = pts[-1]
        d = tangent(pts, 1.0)
        length = max(0.05, stem["tall"] * 0.045)
        centres = [tip - d * 0.004, tip + d * length * 0.15, tip + d * length * 0.7, tip + d * length]
        radii = [r * 1.05, r * 1.45, r * 1.35, r * 0.4]
        wood.tube(centres, radii, [bend] * 4, sides, uv_box=CONE_BOX, segments=3, apex=True, cap=True)

    def _whorls(self, canopy, rng, stem, pts, nodes, lod):
        start = int(len(nodes) * 0.35)
        stride, cards, grow = ((1, 3, 1.0), (2, 2, 1.15), (3, 1, 1.3))[lod]
        names = ("whorl_a", "whorl_b", "whorl_c")
        for i, f in enumerate(nodes[start:-1]):
            if i % stride:
                continue
            centre = resample(pts, f)
            frac = (i + start) / len(nodes)
            reach = stem["tall"] * lerp(0.2, 0.09, frac) * grow
            old = rng.random() < self.shape["leaf_age"] * 0.4
            tile = self.atlas.tiles["whorl_old" if old else names[(i + stem["seed"]) % 3]]
            size = reach / 0.94 / tile.aspect
            spin = rng.uniform(0, tau)
            bend = max(0.0, centre.z / max(stem["tall"], 0.1)) ** 1.6
            for k in range(cards):
                side = horizontal(spin + pi * k / cards)
                # The card hangs from the node: its painted top (the node) sits on the stem.
                canopy.card(centre - UP * size * 0.92, UP, side, size, size * tile.aspect, tile,
                            bend=(min(1.0, bend + 0.1), min(1.0, bend * 0.6 + 0.2)), flutter=(0.9, 0.3),
                            rows=2 if lod < 2 else 1, thick=0.002, face=side.cross(UP))
