"""Tussock: hardy bunchgrass of arid, frozen and burnt ground (Seamless Frontier).

Interpretation (a hardy fictional frontier grass; true grasses appear late in the
Cretaceous): a dense crown of persistent leaf sheaths from which narrow, inrolled leaves
arch outward, living blades inside and straw or grey dead blades on the outside, with a
few wiry flowering culms standing above. Weathering selects the climate: `dry` bleaches
the tuft to sun-cured straw, `snow` rimes the blades and packs snow into the crown, and
`char` leaves black stubble around bright resprouting blades. Under 1000 triangles: one
canopy primitive, two LODs.
"""

from math import cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from . import weathering as wx
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, direction, horizontal, lerp, safe_droop

SPEC = {
    "wind": "grass",
    "atlas_px": 512,
    "lods": 2,
    "canopy_parts": ("foliage",),
}
FAMILY_SEED = 610101
FANS = ("fan_live", "fan_cured", "fan_dead")
BASE = {"live": ((0.20, 0.30, 0.11), (0.42, 0.50, 0.22)),
        "cured": ((0.38, 0.33, 0.18), (0.70, 0.60, 0.36)),
        "dead": ((0.36, 0.33, 0.28), (0.58, 0.54, 0.46))}
ARID = {"live": ((0.30, 0.34, 0.20), (0.56, 0.58, 0.40)),
        "cured": ((0.50, 0.40, 0.22), (0.86, 0.74, 0.48)),
        "dead": ((0.50, 0.46, 0.38), (0.78, 0.72, 0.62))}
COLD = {"live": ((0.24, 0.26, 0.14), (0.44, 0.42, 0.26)),
        "cured": ((0.42, 0.32, 0.20), (0.66, 0.52, 0.34)),
        "dead": ((0.40, 0.38, 0.36), (0.62, 0.60, 0.58))}
RESPROUT = ((0.17, 0.25, 0.09), (0.38, 0.45, 0.17))


def _palette(shape, key):
    dry, snow, char = shape["dry"], shape["snow"], shape["char"]
    if char > 0.0 and key == "live":
        return tuple(fr.mix(a, b, char) for a, b in zip(BASE[key], RESPROUT))
    out = BASE[key]
    out = tuple(fr.mix(a, b, dry) for a, b in zip(out, ARID[key]))
    return tuple(fr.mix(a, b, snow) for a, b in zip(out, COLD[key]))


def _grass_profile(x):
    """Narrow strap with a sheathing base and a long, fine, drawn-out tip."""
    return np.clip(np.minimum(1.0, 0.55 + x / 0.05) * (1.0 - x) ** 0.75, 0.0, 1.0)


def _blade(c, rng, base, angle, length, width, bend, colors, rolled=0.55):
    """One inrolled grass leaf: a gently curved strap with a pale midline and a dry tip."""
    col0, col1 = colors
    split = 0.55
    tip_angle = angle + bend
    mid = (base[0] + cos(angle) * length * split, base[1] + sin(angle) * length * split)
    c.blade(base, angle, length * split + width, width, lambda x: np.clip(np.minimum(1.0, 0.55 + x / 0.08), 0, 1) * (
            1.0 - 0.18 * x), col0, fr.mix(col0, col1, 0.5), relief=0.006, rough=0.7, midrib=width * 0.25, edge=0.3,
            fold=0.2 * rolled, mottling=0.08)
    c.blade(mid, tip_angle, length * (1 - split), width * 0.82, _grass_profile, fr.mix(col0, col1, 0.5), col1,
            relief=0.006, rough=0.68, midrib=width * 0.2, edge=0.3, fold=0.2 * rolled, mottling=0.08)


def _fan(c, rng, tile, colors, count, spread, curl):
    bx, by = tile.base
    for k in range(count):
        f = (k + rng.uniform(-0.3, 0.3)) / max(count - 1, 1) - 0.5
        length = tile.length * rng.uniform(0.7, 0.97) * (1.0 - 0.25 * abs(f))
        tone = rng.uniform(0.85, 1.12)
        cols = (fr.shade(colors[0], tone), fr.shade(colors[1], tone))
        _blade(c, rng, (bx + f * tile.width * 0.18, by + 0.004), pi / 2 - f * spread, length,
               tile.width * rng.uniform(0.022, 0.03), -f * curl * rng.uniform(0.6, 1.4), cols)


def _culm(c, rng, tile, colors):
    """Wiry flowering stems ending in narrow, open, nodding panicles of fine spikelets."""
    bx, by = tile.base
    for k in range(2):
        f = (k - 0.5) * 0.35
        top_t = rng.uniform(0.85, 0.97)
        pts, angles = cv.curve((bx + f * tile.width * 0.3, by + 0.004), pi / 2 - f * 0.2, tile.length * top_t,
                               -f * 0.6 - 0.15, count=14)
        for a, b in zip(pts, pts[1:]):
            c.stroke(a, b, tile.width * 0.008, tile.width * 0.006, colors[0], relief=0.005, shade=0.3)
        for j in range(9):
            t = 0.58 + 0.4 * j / 8
            p, a = cv.along(pts, angles, t)
            side = 1 if j % 2 else -1
            ln = tile.length * 0.085 * (1.15 - 0.7 * (t - 0.58) / 0.4)
            ang = a + side * rng.uniform(0.35, 0.6)
            branch, bangles = cv.curve(p, ang, ln, -side * 0.3, count=4)
            for q0, q1 in zip(branch, branch[1:]):
                c.stroke(q0, q1, tile.width * 0.004, tile.width * 0.003, colors[0], relief=0.003, shade=0.2)
            for m in range(3):
                q, qa = cv.along(branch, bangles, 0.35 + 0.3 * m)
                c.blade(q, qa + side * 0.2, ln * 0.32, ln * 0.07, fr.lanceolate(0.6), colors[0], colors[1],
                        relief=0.008, rough=0.66, mottling=0.15)


def _stubble(c, rng, tile, colors):
    """Burnt or grazed stubble: short broken sheaths with charred ends."""
    bx, by = tile.base
    for k in range(18):
        f = rng.uniform(-0.5, 0.5)
        ln = tile.length * rng.uniform(0.25, 0.75)
        top = (bx + f * tile.width * 0.8 + rng.uniform(-0.01, 0.01), by + ln)
        c.stroke((bx + f * tile.width * 0.6, by + 0.004), top, tile.width * 0.02, tile.width * 0.014,
                 fr.mix(colors[0], colors[1], rng.random()), relief=0.008, shade=0.4)


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    for k, name in enumerate(FANS):
        tile = atlas.tile(name, k / 3, 0.36, (k + 1) / 3, 1.0)
        key = name.split("_")[1]
        with c.clipped(tile.box):
            _fan(c, rng, tile, _palette(shape, key), 11 if key != "dead" else 9, 1.4 if key != "dead" else 2.0,
                 0.5 if key == "live" else 0.9)
    tile = atlas.tile("culm", 0.0, 0.0, 0.22, 0.36)
    with c.clipped(tile.box):
        _culm(c, rng, tile, _palette(shape, "cured"))
    tile = atlas.tile("stubble", 0.22, 0.0, 0.6, 0.36)
    with c.clipped(tile.box):
        _stubble(c, rng, tile, _palette(shape, "dead"))
    seed = FAMILY_SEED + 17
    if shape["char"] > 0.0:
        wx.scorch(c, shape["char"], seed, box=atlas.tiles["fan_dead"].box, ember=0.15)
        wx.scorch(c, shape["char"] * 0.75, seed + 1, box=atlas.tiles["fan_cured"].box, ember=0.3)
        wx.scorch(c, shape["char"], seed + 2, box=atlas.tiles["stubble"].box)
    wx.dust(c, shape["dry"] * 0.5, seed + 3)
    if shape["snow"] > 0.0:
        wx.hoarfrost(c, shape["snow"], seed + 4)
    atlas.tile("snow", 0.6, 0.0, 1.0, 0.36)
    wx.paint_snow(c, atlas.tiles["snow"].box, seed + 5)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=70.0), atlas


def paint_bark(shape):
    return None


class Plant:
    """A crown of fanned blade cards, crossed culm cards and, in cold or burnt ground,
    a snow cap or a ring of stubble."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.crown = h * 0.16 * w
        char = shape["char"]
        self.fans = []
        count = int(24 * (0.7 + 0.4 * shape["density"]))
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.25, 0.25)
            u = i / count
            outer = 1.0 - u
            elev = lerp(0.55, 1.35, u ** 0.9) + rng.uniform(-0.1, 0.1)
            if outer > 0.62:
                tile = "fan_dead" if rng.random() < 0.7 else "fan_cured"
            elif outer > 0.3:
                tile = "fan_cured" if rng.random() < 0.6 + 0.3 * shape["dry"] else "fan_live"
            else:
                tile = "fan_live" if rng.random() < 0.8 - 0.4 * shape["dry"] else "fan_cured"
            length = h * rng.uniform(0.78, 1.05) * lerp(1.05, 0.9, u)
            if char > 0.0 and tile == "fan_dead":
                length *= lerp(1.0, 0.55, char)
            if char > 0.0 and tile == "fan_live":
                length *= lerp(1.0, 0.7, char)
            self.fans.append({"az": az, "elev": elev, "u": u, "tile": tile, "length": length,
                              "droop": (0.9 * outer + 0.2) * (0.5 + 0.9 * shape["curvature"]),
                              "twist": rng.uniform(-0.5, 0.5)})
        self.culms = []
        for k in range(int(rng.uniform(2, 4.5) * (1.0 - 0.7 * char))):
            a = rng.uniform(0, tau)
            self.culms.append({"pos": horizontal(a) * self.crown * rng.uniform(0.0, 0.6),
                               "lean": direction(a, rng.uniform(1.25, 1.45)), "length": h * rng.uniform(1.05, 1.3),
                               "spin": rng.uniform(0, tau)})
        self.stubble = [rng.uniform(0, tau) for _ in range(int(6 * char))]
        self.drifts = [(rng.uniform(0, tau), rng.uniform(0.6, 1.0)) for _ in range(2)]
        self.trunk = (0.0, 0.0)

    def mesh(self, lod):
        canopy = PlantMesh()
        rows = (3, 2)[lod]
        keep = (1.0, 0.6)[lod]
        for i, fan in enumerate(self.fans):
            if int((i + 1) * keep) == int(i * keep):
                continue
            tile = self.atlas.tiles[fan["tile"]]
            origin = horizontal(fan["az"]) * self.crown * lerp(0.9, 0.3, fan["u"]) - UP * 0.02
            d = direction(fan["az"], fan["elev"])
            length = fan["length"] * (1.1 if lod else 1.0)
            droop = safe_droop(origin.z + 0.03, fan["elev"], length, fan["droop"], floor=0.01)
            canopy.card(origin, d, horizontal(fan["az"] + pi / 2), length, length * tile.aspect * (1.15 if lod else 1.0),
                        tile, bend=(0.0, 1.0), flutter=(0.0, 1.0), droop=droop, twist=fan["twist"], cup=0.1,
                        outward=Vector((0, 0, -0.3)), soft=0.45, rows=rows, thick=0.0015, face=UP)
        tile = self.atlas.tiles["culm"]
        for culm in self.culms[: len(self.culms) if lod == 0 else 2]:
            for k in range(2 if lod == 0 else 1):
                side = horizontal(culm["spin"] + k * pi / 2)
                canopy.card(culm["pos"] - UP * 0.02, culm["lean"], side, culm["length"], culm["length"] * tile.aspect,
                            tile, bend=(0.0, 1.0), flutter=(0.1, 1.0), rows=2, thick=0.0015, face=side.cross(UP))
        tile = self.atlas.tiles["stubble"]
        for k, az in enumerate(self.stubble if lod == 0 else self.stubble[::2]):
            size = self.height * 0.4
            side = horizontal(az + pi / 2)
            canopy.card(horizontal(az) * self.crown * 1.1 - UP * 0.02, direction(az, 1.2), side, size,
                        size * tile.aspect, tile, bend=(0.0, 0.3), flutter=(0.0, 0.2), rows=1, thick=0.0015, face=UP)
        if self.shape["snow"] > 0.0:
            snow = self.atlas.tiles["snow"]
            amount = self.shape["snow"]
            wx.dome(canopy, (0, 0, 0), self.crown * 1.25, self.height * 0.14 * amount + 0.02, snow,
                    sides=(10, 7)[lod], rings=(3, 2)[lod], sink=0.03, phase=1.3)
            for az, size in self.drifts[: (2, 1)[lod]]:
                centre = horizontal(az) * self.crown * 1.6
                wx.dome(canopy, centre, self.crown * size, 0.035 * amount, snow, sides=(8, 6)[lod], rings=2,
                        squash=(1.3, 0.8), sink=0.02, phase=az)
        return None, canopy
