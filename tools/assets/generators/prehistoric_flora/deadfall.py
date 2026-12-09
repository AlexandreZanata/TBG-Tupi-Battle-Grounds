"""Deadfall: a windthrown trunk lying on the ground with its root plate torn up (Seamless Frontier).

Interpretation (a generic fallen conifer of the frontier woods): the trunk lies along the
ground, slightly bowed and half sunk into the litter; at one end the upturned root plate
stands on edge, a fan of torn, tapering roots bared to the air; at the other the stem
snapped into long splinters; a few branch stubs remain. `height_m` is the log length.
Temperate logs are nurse logs: cushions of moss ride the upper side and small ferns
root in them (`density` sets how many). `snow` lays a pillow of snow along the log and
drifts against it, `dry` bleaches the wood silver, `char` blackens it. Wood is rigid; the
moss, snow and ferns are labelled with the trunk so they never fade at the camera.
"""

from math import atan2, cos, pi, sin, tau
from random import Random

import numpy as np
from mathutils import Vector

from . import canvas as cv
from . import fronds as fr
from . import weathering as wx
from . import woods
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, horizontal, lerp, resample, tangent

SPEC = {
    "wind": "groundcover",
    "wood_wind": "rigid",
    "atlas_px": 512,
    "bark_px": 1024,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("main_trunk", "foliage"),
}
FAMILY_SEED = 660606
MOSS = ((0.06, 0.10, 0.03), (0.17, 0.23, 0.07), (0.31, 0.36, 0.12))
SOIL = ((0.10, 0.075, 0.05), (0.22, 0.17, 0.11))
FERN = ((0.18, 0.30, 0.10), (0.32, 0.44, 0.17))


def _moss_amount(shape):
    return max(0.0, 1.0 - 1.4 * max(shape["dry"], shape["char"], shape["snow"]))


def _paint_moss(c, rng, box):
    """Cushion moss: a dense felt of tiny shoots, brighter tips, darker hollows."""
    u0, v0, u1, v1 = box
    nrng = np.random.default_rng(FAMILY_SEED + 7)
    sl = (slice(int(v0 * c.n), int(v1 * c.n)), slice(int(u0 * c.n), int(u1 * c.n)))
    rows, cols = sl[0].stop - sl[0].start, sl[1].stop - sl[1].start
    size = max(rows, cols)
    lumps = cv.fbm(nrng, size, 6, octaves=4)[:rows, :cols]
    fine = cv.fbm(nrng, size, 40, octaves=2)[:rows, :cols]
    light = np.clip(0.25 + 0.7 * lumps + 0.35 * (fine - 0.5), 0.0, 1.0)
    dark, mid, tip = (np.asarray(m, np.float32) for m in MOSS)
    rgb = np.where(light[..., None] < 0.5, dark + (mid - dark) * (light[..., None] * 2.0),
                   mid + (tip - mid) * (light[..., None] * 2.0 - 1.0))
    c.rgb[sl] = rgb
    c.height[sl] = 0.05 * lumps + 0.02 * fine
    c.rough[sl] = 0.85
    c.alpha[sl] = 1.0
    # Sporophytes: fine russet setae standing out of the felt.
    for _ in range(160):
        p = (rng.uniform(u0 + 0.01, u1 - 0.01), rng.uniform(v0 + 0.01, v1 - 0.01))
        a = pi / 2 + rng.uniform(-0.5, 0.5)
        q = (p[0] + cos(a) * 0.012, p[1] + sin(a) * 0.012)
        c.stroke(p, q, 0.0012, 0.0008, (0.42, 0.24, 0.10), relief=0.01, rough=0.6)
        c.disc(q, 0.0022, 0.0016, a, (0.50, 0.32, 0.14), relief=0.01)


def _paint_soil(c, rng, box):
    """Root-plate earth: dark humus clods with pale stones and a web of torn fine roots."""
    u0, v0, u1, v1 = box
    nrng = np.random.default_rng(FAMILY_SEED + 8)
    sl = (slice(int(v0 * c.n), int(v1 * c.n)), slice(int(u0 * c.n), int(u1 * c.n)))
    rows, cols = sl[0].stop - sl[0].start, sl[1].stop - sl[1].start
    clods = cv.fbm(nrng, max(rows, cols), 7, octaves=4)[:rows, :cols]
    dark, light = (np.asarray(m, np.float32) for m in SOIL)
    c.rgb[sl] = dark + (light - dark) * np.clip(clods * 1.3 - 0.2, 0.0, 1.0)[..., None]
    c.height[sl] = 0.06 * clods
    c.rough[sl] = 0.9
    c.alpha[sl] = 1.0
    for _ in range(40):
        p = (rng.uniform(u0, u1), rng.uniform(v0, v1))
        c.disc(p, rng.uniform(0.003, 0.009), rng.uniform(0.003, 0.007), rng.uniform(0, pi),
               fr.shade((0.42, 0.38, 0.32), rng.uniform(0.8, 1.2)), relief=0.02, rough=0.7)
    for _ in range(70):
        a = rng.uniform(0, tau)
        p = (rng.uniform(u0, u1), rng.uniform(v0, v1))
        q = (p[0] + cos(a) * rng.uniform(0.02, 0.06), p[1] + sin(a) * rng.uniform(0.02, 0.06))
        c.stroke(p, q, rng.uniform(0.0015, 0.003), 0.0008, (0.30, 0.22, 0.15), relief=0.015, rough=0.8)


def _fern(c, rng, tile, palette):
    bx, by = tile.base
    col0, col1 = palette
    pinnule = fr.blade_pinna(fr.lanceolate(0.55), 0.42, (col0, col1), veins=fr.pinnate_veins(4), rough=0.62)

    def extent(t):
        return 0.2 * min(1.0, 0.5 + t / 0.25) * (1.0 - 0.85 * max(0.0, (t - 0.3) / 0.7) ** 1.1) + 0.012

    fr.pinnate(c, rng, (bx, by + 0.003), pi / 2 + rng.uniform(-0.04, 0.04), tile.length * 0.96, tile.width * 0.024,
               pinnule, 13, extent, insert=1.0, bend=rng.uniform(-0.1, 0.1), rachis_color=(0.28, 0.27, 0.14),
               start=0.08, alternate=0.3)


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    moss = atlas.tile("moss", 0.0, 0.0, 0.34, 0.5)
    _paint_moss(c, rng, moss.box)
    snow = atlas.tile("snow", 0.34, 0.0, 0.67, 0.5)
    wx.paint_snow(c, snow.box, FAMILY_SEED + 2)
    soil = atlas.tile("soil", 0.67, 0.0, 1.0, 0.5)
    with c.clipped(soil.box):
        _paint_soil(c, rng, soil.box)
    for k in range(3):
        tile = atlas.tile(f"fern_{k}", k / 3, 0.5, (k + 1) / 3, 1.0)
        with c.clipped(tile.box):
            _fern(c, rng, tile, FERN if k < 2 else (fr.shade(FERN[0], 1.25), fr.shade(FERN[1], 1.15)))
    if shape["snow"] > 0.0:
        wx.hoarfrost(c, shape["snow"] * 0.5, FAMILY_SEED + 1, box=(0.0, 0.5, 1.0, 1.0))
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=90.0), atlas


def paint_bark(shape, size=1024):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    dry, char = shape["dry"], shape["char"]
    dead = woods.deadwood(FAMILY_SEED + 3, size, tint=tint, bark_left=0.55 * (1.0 - dry) + 0.1,
                          warmth=0.55 * (1.0 - dry))
    fresh = woods.living_bark(FAMILY_SEED + 4, size, base=(0.27, 0.21, 0.16), tint=tint, plates=0.6)
    maps = woods.blend(fresh, dead, 0.45 + 0.55 * dry)
    moss = _moss_amount(shape)
    if moss > 0.0:
        # Green film of algae and moss in the bark furrows of a damp log.
        rng = np.random.default_rng(FAMILY_SEED + 5)
        patch = np.clip((cv.fbm(rng, size, 6, octaves=4) - 0.45) * 3.0, 0.0, 1.0) * moss
        film = np.asarray((0.20, 0.27, 0.09), np.float32)
        maps["color"] = (maps["color"] * (1 - 0.6 * patch[..., None]) + film * 0.6 * patch[..., None]).astype(np.float32)
    if char > 0.0:
        maps = woods.blend(maps, woods.charred(FAMILY_SEED + 6, size, tint=tint), min(1.0, char * 1.15))
    if shape["snow"] > 0.0:
        maps["color"] = (maps["color"] * (1.0 - 0.25 * shape["snow"])).astype(np.float32)
    return maps


class Plant:
    """Seeded deadfall: bowed log, upturned root plate, splintered break, stubs, moss or snow."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        length = self.length = shape["height_m"]
        w = shape["width_scale"]
        self.r0 = length * 0.048 * (0.8 + 0.4 * w)
        yaw = rng.uniform(0, tau)
        axis = horizontal(yaw)
        side = horizontal(yaw + pi / 2)
        self.axis, self.side = axis, side
        bow = (0.3 + shape["curvature"]) * 0.035 * length * rng.choice((-1, 1))
        self.pts = []
        for i in range(13):
            t = i / 12
            r = self.radius(t)
            lift = 0.3 * self.r0 * (1.0 - t) ** 3
            self.pts.append(axis * (t - 0.4) * length + side * bow * sin(pi * t) + UP * (r * 0.62 + lift))
        self.plate_r = self.r0 * rng.uniform(2.4, 2.9)
        self.plate_z = self.plate_r * 0.5
        self.roots = []
        count = rng.randint(13, 16)
        for k in range(count):
            # Around the axis: 0 = up; the lower part of the plate stays in the ground.
            theta = -2.0 + 4.0 * (k + rng.uniform(0.1, 0.9)) / count
            self.roots.append({"theta": theta, "reach": self.plate_r * rng.uniform(0.75, 1.25),
                               "r": self.r0 * rng.uniform(0.16, 0.3), "back": rng.uniform(0.1, 0.45) * self.r0,
                               "curl": rng.uniform(-0.5, 0.5), "sag": rng.uniform(0.0, 0.25),
                               "broken": rng.random() < 0.45, "fork": rng.random() < 0.6,
                               "fork_t": rng.uniform(0.35, 0.65), "fork_a": rng.choice((-1, 1)) * rng.uniform(0.4, 0.8),
                               "face": rng.uniform(0.0, 0.5)})
        self.stubs = []
        for k in range(rng.randint(3, 5)):
            t = rng.uniform(0.3, 0.92)
            around = rng.choice((-1, 1)) * rng.uniform(0.2, 1.3)
            self.stubs.append({"t": t, "around": around, "length": rng.uniform(0.25, 0.9) * self.r0 * 3,
                               "r": self.radius(t) * rng.uniform(0.25, 0.4)})
        self.splinters = [(rng.uniform(-pi, pi), rng.uniform(0.6, 1.5)) for _ in range(rng.randint(4, 6))]
        self.moss = _moss_amount(shape) * shape["density"]
        self.patches = []
        t = rng.uniform(0.05, 0.2)
        while t < 0.9:
            span = rng.uniform(0.15, 0.4) * (0.6 + 0.6 * min(self.moss, 1.0))
            self.patches.append((t, min(t + span, 0.95), rng.uniform(-0.25, 0.25)))
            t += span + rng.uniform(0.05, 0.25) / max(self.moss, 0.3)
        self.fern_seed = rng.randrange(1 << 30)
        self.height = max(p.z for p in self.pts) + self.plate_r
        self.trunk = (self.r0, self.height)

    def radius(self, t):
        flare = 1.0 + 0.35 * max(0.0, 1.0 - t / 0.1) ** 2
        return self.r0 * (1.0 - 0.42 * t) * flare

    def _around(self, t, angle, out=1.0):
        """Point on the log surface at `t`, `angle` radians from the top around the axis."""
        centre = resample(self.pts, t)
        normal = UP * cos(angle) + self.side * sin(angle)
        return centre + normal * self.radius(t) * out, normal

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        sides = (14, 9, 6)[lod]
        radii = [self.radius(i / 12) for i in range(13)]
        wood.tube(self.pts, radii, [0.0] * 13, sides, tile_len=1.6, segments=(16, 9, 6)[lod],
                  profile=lambda t, a: 1.0 + 0.1 * max(0.0, 1 - t / 0.1) * cos(a * 6.0) + 0.025 * sin(a * 3 + t * 11),
                  cap=True)
        end = self.pts[-1]
        end_r = radii[-1]
        head = tangent(self.pts, 1.0)
        for angle, scale in self.splinters[: (6, 4, 0)[lod]]:
            normal = UP * cos(angle) + self.side * sin(angle)
            base = end + normal * end_r * 0.45 - head * 0.06
            tip = base + (head + normal * 0.15).normalized() * scale * end_r * 1.8
            wood.tube([base, base.lerp(tip, 0.5), tip], [end_r * 0.35, end_r * 0.2, 0.004], [0.0] * 3, 4, segments=2,
                      apex=True)
        for root in self.roots[: (16, 11, 7)[lod]]:
            self._root(wood, root, lod)
        self._plate(canopy, lod)
        for stub in self.stubs[: (5, 4, 2)[lod]]:
            base, normal = self._around(stub["t"], stub["around"], 0.8)
            tip = base + (normal + head * 0.35).normalized() * stub["length"]
            wood.tube([base, base.lerp(tip, 0.5), tip], [stub["r"], stub["r"] * 0.85, stub["r"] * 0.7], [0.0] * 3,
                      (6, 5, 4)[lod], segments=2, apex=False, cap=True)
        if self.moss > 0.05:
            self._moss(canopy, lod)
            self._ferns(canopy, lod)
        if self.shape["snow"] > 0.0:
            self._snow(canopy, lod)
        return wood, (canopy if canopy.triangles else None)

    def _plate(self, canopy, lod):
        """The torn-up disc of earth held in the roots, standing on edge at the butt."""
        butt = self.pts[0]
        centre = Vector((butt.x, butt.y, self.plate_z)) - self.axis * self.r0 * 0.35
        depth = self.r0 * 0.7
        pts = [centre - self.axis * depth * (j / 3 - 0.5) for j in range(4)]
        widths = [self.plate_r * f for f in (0.6, 0.9, 0.88, 0.55)]
        thicks = [self.plate_r * f * 0.92 for f in (0.6, 0.9, 0.88, 0.55)]
        wx.pillow(canopy, pts, widths, thicks, self.atlas.tiles["soil"], [0.0] * 4, sides=(14, 10, 7)[lod], sag=1.0)

    def _root(self, wood, root, lod):
        """A torn root fanning out over the plate's face, sagging and curling back at the tip."""
        butt = self.pts[0]
        # Some roots run over the plate's back face, the rest fringe its rim.
        start = Vector((butt.x, butt.y, self.plate_z * 0.8)) - self.axis * self.r0 * (0.5 + root["face"])
        theta = root["theta"]
        out = UP * cos(theta) + self.side * sin(theta)
        steps = (7, 5, 4)[lod]

        def path(origin, direction, reach, r0, fraction):
            pts = []
            for j in range(steps + 1):
                f = j / steps
                swirl = direction * cos(root["curl"] * f) + self.axis.cross(direction) * sin(root["curl"] * f)
                p = origin + swirl * reach * f - self.axis * (root["back"] * f ** 1.5) - UP * root["sag"] * reach * f * f
                pts.append(p)
            tip = 0.35 if root["broken"] else 0.05
            rr = [max(r0 * (1.0 - (1.0 - tip) * (j / steps) ** 0.8), 0.008) for j in range(steps + 1)]
            return pts, rr

        pts, rr = path(start + out * self.r0 * 0.4, out, self.r0 * 0.3 + root["reach"], root["r"], 1.0)
        for p in pts:
            p.z = max(p.z, rr[0] * 0.3 - 0.15)
        wood.tube(pts, rr, [0.0] * len(pts), (7, 5, 4)[lod], tile_len=0.6, segments=(6, 4, 3)[lod],
                  apex=not root["broken"], cap=True, profile=lambda t, a: 1.0 + 0.15 * (1 - t) * cos(2 * a))
        if root["fork"] and lod < 2:
            k = int(root["fork_t"] * steps)
            d = (out * cos(root["fork_a"]) + self.axis.cross(out) * sin(root["fork_a"])).normalized()
            sub, sub_r = path(pts[k], d, root["reach"] * 0.5, rr[k] * 0.6, 0.5)
            wood.tube(sub, sub_r, [0.0] * len(sub), (5, 4)[lod], tile_len=0.6, segments=(4, 3)[lod], apex=True,
                      cap=True)

    def _moss(self, canopy, lod):
        tile = self.atlas.tiles["moss"]
        count = (9, 6, 4)[lod]
        for t0, t1, offset in self.patches:
            pts, widths, thicks = [], [], []
            for j in range(count):
                t = lerp(t0, t1, j / (count - 1))
                taper = sin(pi * (0.08 + 0.84 * j / (count - 1))) ** 0.6
                p, _ = self._around(t, offset, 0.84)
                pts.append(p)
                widths.append(self.radius(t) * (0.6 + 0.35 * min(self.moss, 1.0)) * taper + 0.01)
                thicks.append((0.015 + 0.03 * min(self.moss, 1.0)) * taper + 0.004)
            wx.pillow(canopy, pts, widths, thicks, tile, [0.0] * count, sides=(8, 6, 5)[lod], sag=0.6)

    def _ferns(self, canopy, lod):
        rng = Random(self.fern_seed)
        clumps = round((6, 3, 0)[lod] * min(self.moss, 1.2))
        for k in range(clumps):
            if k % 3 == 2:
                # A clump on the ground in the lee of the log.
                t = rng.uniform(0.2, 0.8)
                base = resample(self.pts, t) + self.side * rng.choice((-1, 1)) * self.radius(t) * 1.2
                base = Vector((base.x, base.y, -0.02))
            else:
                t0, t1, offset = self.patches[k % len(self.patches)]
                base, normal = self._around(rng.uniform(t0, t1), offset, 0.95)
            fronds = (6, 4)[lod]
            size = rng.uniform(0.45, 0.8) * min(1.0, self.length / 6.0 + 0.4)
            spin = rng.uniform(0, tau)
            for j in range(fronds):
                tile = self.atlas.tiles[f"fern_{rng.randrange(3)}"]
                az = spin + tau * j / fronds + rng.uniform(-0.3, 0.3)
                out = horizontal(az)
                d = (out * 0.8 + UP * rng.uniform(0.6, 1.1)).normalized()
                canopy.card(base, d, out.cross(UP), size, size * tile.aspect, tile, bend=(0.0, 0.6),
                            flutter=(0.0, 0.5), droop=0.6, cup=0.15, rows=(3, 2)[lod], thick=0.002,
                            outward=base - UP * 0.1, soft=0.4)

    def _snow(self, canopy, lod):
        tile = self.atlas.tiles["snow"]
        amount = self.shape["snow"]
        count = (12, 7, 5)[lod]
        pts, widths, thicks = [], [], []
        for j in range(count):
            t = lerp(0.04, 0.96, j / (count - 1))
            taper = sin(pi * (0.05 + 0.9 * j / (count - 1))) ** 0.4
            p, _ = self._around(t, 0.0, 0.8)
            pts.append(p)
            widths.append(self.radius(t) * (0.7 + 0.2 * amount) * taper + 0.01)
            thicks.append((0.04 + 0.1 * amount) * taper + 0.006)
        wx.pillow(canopy, pts, widths, thicks, tile, [0.0] * count, sides=(10, 7, 6)[lod], sag=0.5)
        # Drifts banked against both flanks of the log.
        for k, sign in enumerate((1, -1)[: (2, 2, 1)[lod]]):
            centre = resample(self.pts, 0.5 + 0.1 * sign)
            centre = Vector((centre.x, centre.y, 0.0)) + self.side * sign * self.r0 * 0.75
            wx.dome(canopy, centre, self.length * 0.18, self.r0 * (0.45 + 0.5 * amount), tile, sides=(14, 9, 7)[lod],
                    rings=(4, 3, 2)[lod], squash=(1.0, 0.35), sink=0.05, wobble=0.06, phase=k * 1.7,
                    yaw=atan2(self.axis.y, self.axis.x))
