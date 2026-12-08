"""Snag: a standing dead tree on eroded ground, bleached by sun or blackened by fire.

Interpretation (a generic dead hardwood of the frontier's dry woods): a leaning, spiral-
grained trunk with a splintered top, a few heavy limbs that fork into thinning branches
(some snapped off as stubs) and fine dead twigs carried on cards. Erosion has stripped
the soil from the root plate, so buttress roots arch over the ground before diving in.
`dry` sets the sun-bleached silver deadwood of desert and badland snags, `char` the
alligatored charcoal of a burnt forest. Wood is rigid; the twig cards never flutter.
"""

from math import cos, pi, sin, tau
from random import Random

from mathutils import Vector

from . import canvas as cv
from . import woods
from .atlas import Atlas
from .geometry import PlantMesh
from .growth import UP, arc, direction, horizontal, lerp, resample, tangent

SPEC = {
    "wind": "rigid",
    "atlas_px": 512,
    "bark_px": 1024,
    "lods": 3,
    "wood_parts": ("roots", "main_trunk", "structural_branches"),
    "canopy_parts": ("twigs",),
}
FAMILY_SEED = 620202
SILVER = (0.58, 0.55, 0.50)
CHAR_TWIG = (0.07, 0.065, 0.06)


def _twig(c, rng, base, angle, length, width, color, depth=0):
    pts, angles = cv.curve(base, angle, length, rng.uniform(-0.5, 0.5), count=6)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        f0, f1 = i / 6, (i + 1) / 6
        c.stroke(a, b, width * (1 - 0.7 * f0), width * (1 - 0.7 * f1), color, relief=0.01, shade=0.45, rough=0.85)
    if depth < 3:
        for k in range(rng.randint(1, 3)):
            t = rng.uniform(0.3, 0.85)
            p, a = cv.along(pts, angles, t)
            side = 1 if (k + depth) % 2 else -1
            _twig(c, rng, p, a + side * rng.uniform(0.4, 0.8), length * rng.uniform(0.4, 0.6) * (1 - 0.3 * t),
                  width * 0.62, color, depth + 1)


def paint_foliage(shape):
    atlas = Atlas(512, FAMILY_SEED)
    c = atlas.canvas
    rng = Random(FAMILY_SEED)
    char = shape["char"]
    color = tuple(a + (b - a) * char for a, b in zip(SILVER, CHAR_TWIG))
    for k in range(3):
        tile = atlas.tile(f"twigs_{k}", k / 3, 0.0, (k + 1) / 3, 1.0)
        bx, by = tile.base
        with c.clipped(tile.box):
            for j in range(3):
                f = (j - 1) * 0.3
                _twig(c, rng, (bx + f * tile.width * 0.2, by + 0.004), pi / 2 - f * 0.9,
                      tile.length * rng.uniform(0.5, 0.62), tile.width * 0.028, color)
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    return atlas.finish(tint, normal_strength=60.0), atlas


def paint_bark(shape, size=1024):
    tint = (shape["tint_r"], shape["tint_g"], shape["tint_b"])
    dead = woods.deadwood(FAMILY_SEED + 3, size, tint=tint, warmth=0.25 * (1.0 - shape["dry"]))
    if shape["char"] <= 0.0:
        return dead
    return woods.blend(dead, woods.charred(FAMILY_SEED + 4, size, tint=tint), min(1.0, shape["char"] * 1.15))


class Plant:
    """Seeded snag skeleton: root plate, leaning trunk with a splintered top, forked limbs."""

    def __init__(self, shape, seed, atlas):
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.r_base = h * 0.036 * (0.8 + 0.4 * w)
        lean = horizontal(rng.uniform(0, tau))
        top = rng.uniform(0.74, 0.86)
        self.top_t = top
        bow = horizontal(rng.uniform(0, tau))
        self.trunk_pts = [Vector((0, 0, -0.3))] + [
            Vector((0, 0, h * top * t)) + lean * (0.05 * h * t ** 1.6) + bow * (0.035 * h * sin(t * pi))
            for t in [i / 12 for i in range(1, 13)]]
        self.trunk = (self._radius(1.0 / (h * top)), h * 0.4)
        self.roots = []
        count = rng.randint(5, 7)
        for k in range(count):
            az = tau * k / count + rng.uniform(-0.35, 0.35)
            self.roots.append({"az": az, "reach": h * rng.uniform(0.07, 0.19) * (0.8 + 0.4 * w),
                               "arch": rng.uniform(0.0, 0.03) * h, "r": self.r_base * rng.uniform(0.4, 0.62),
                               "swing": rng.uniform(-0.35, 0.35)})
        self.limbs = []
        count = int(rng.uniform(3, 5.5) * (0.8 + 0.3 * shape["density"]))
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.4, 0.4)
            t = lerp(0.42, 0.9, (i + rng.uniform(0, 0.8)) / count)
            elev = rng.uniform(0.45, 1.05)
            length = h * rng.uniform(0.32, 0.48) * (1.2 - 0.45 * t)
            broken = rng.random() < 0.22
            start = resample(self.trunk_pts, (t * h * top + 0.3) / (h * top + 0.3))
            pts = arc(start, direction(az, elev), length * (0.35 if broken else 1.0),
                      gravity=0.25 + 0.4 * shape["curvature"], count=7, wobble=0.18 * length, rng=rng)
            r = self._radius(t) * rng.uniform(0.5, 0.66)
            forks = []
            if not broken:
                for k in range(rng.randint(2, 3)):
                    f = rng.uniform(0.4, 0.85)
                    forks.append(self._fork(rng, pts, f, length * rng.uniform(0.4, 0.62) * (1.15 - 0.5 * f),
                                            r * (1 - 0.7 * f) * 0.8, az, k, depth=0))
            self.limbs.append({"t": t, "pts": pts, "broken": broken, "forks": forks, "r": r})
        self.splinters = [(rng.uniform(0, tau), rng.uniform(0.6, 1.4)) for _ in range(rng.randint(3, 5))]
        self.twig_seed = rng.randrange(1 << 30)

    def _fork(self, rng, pts, f, length, r, az, k, depth):
        anchor = resample(pts, f)
        head = tangent(pts, f)
        side = horizontal(az + (pi / 2 if k % 2 else -pi / 2))
        d = (head * 0.7 + side * rng.uniform(0.3, 0.7) + UP * rng.uniform(0.05, 0.5)).normalized()
        path = arc(anchor, d, length, gravity=0.25, count=5, wobble=0.15 * length, rng=rng)
        subs = []
        if depth == 0:
            for j in range(rng.randint(1, 2)):
                g = rng.uniform(0.45, 0.85)
                subs.append(self._fork(rng, path, g, length * rng.uniform(0.45, 0.6), r * (1 - 0.7 * g) * 0.8,
                                       az + rng.uniform(-1, 1), j + 1, depth=1))
        return {"path": path, "r": max(r, 0.012), "subs": subs}

    def _radius(self, t):
        t = min(max(t, 0.0), 1.0)
        flare = 1.0 + 0.9 * max(0.0, 1.0 - t / 0.08) ** 2
        return max(self.r_base * (1.0 - 0.7 * t ** 0.9) * flare, 0.03)

    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        h = self.height
        sides = (12, 8, 6)[lod]
        span = h * self.top_t
        radii = [self._radius(max(p.z, 0.0) / span) for p in self.trunk_pts]
        wood.tube(self.trunk_pts, radii, [0.0] * len(radii), sides, tile_len=1.4, segments=(14, 9, 6)[lod],
                  profile=lambda t, a: 1.0 + 0.12 * max(0.0, 1 - t / 0.12) * cos(a * 5.0) + 0.03 * sin(a * 3 + t * 9))
        top = self.trunk_pts[-1]
        top_r = radii[-1]
        for az, length in self.splinters[: (5, 3, 0)[lod]]:
            base = top + horizontal(az) * top_r * 0.4 - UP * 0.08
            tip = base + (UP + horizontal(az) * 0.2).normalized() * length * top_r * 2.2
            wood.tube([base, base.lerp(tip, 0.5), tip], [top_r * 0.4, top_r * 0.22, 0.004], [0.0] * 3, 4,
                      segments=2, apex=True)
        for root in self.roots[: (7, 6, 4)[lod]]:
            self._root(wood, root, lod)
        rng = Random(self.twig_seed)
        keep = (1.0, 0.55, 0.3)[lod]
        tips = []
        for limb in self.limbs:
            pts = limb["pts"]
            n = len(pts)
            wood.tube(pts, [limb["r"] * (1 - 0.72 * i / (n - 1)) for i in range(n)], [0.0] * n, (8, 6, 4)[lod],
                      tile_len=0.9, segments=(6, 4, 3)[lod], apex=not limb["broken"], cap=True)
            if limb["broken"]:
                continue
            tips.append(pts)
            for fork in limb["forks"]:
                self._branch(wood, fork, lod, tips, 0)
        for i, path in enumerate(tips):
            if int((i + 1) * keep) == int(i * keep):
                continue
            self._twigs(canopy, rng, path, lod)
        return wood, canopy

    def _branch(self, wood, fork, lod, tips, depth):
        if lod == 2 and depth > 0:
            return
        path, r = fork["path"], fork["r"]
        n = len(path)
        wood.tube(path, [max(r * (1 - 0.8 * i / (n - 1)), 0.005) for i in range(n)], [0.0] * n,
                  (6, 4, 3)[lod] if depth == 0 else (4, 3, 3)[lod], segments=(4, 3, 2)[lod], apex=True)
        tips.append(path)
        for sub in fork["subs"]:
            if lod == 0 or depth == 0:
                self._branch(wood, sub, lod, tips, depth + 1)

    def _root(self, wood, root, lod):
        """A root bared by erosion: it leaves the flare, arches low over the ground, then dives in."""
        az, reach, arch = root["az"], root["reach"], root["arch"]
        start_z = self.r_base * 0.95
        pts = []
        for j in range(8):
            f = j / 7
            d = horizontal(az + root["swing"] * f)
            z = start_z * (1 - f) ** 1.2 + arch * sin(pi * f) - 0.3 * f ** 2.5
            pts.append(d * (self.r_base * 0.4 + reach * f) + UP * z)
        rr = [root["r"] * (1 - 0.6 * j / 7) for j in range(8)]
        wood.tube(pts, rr, [0.0] * 8, (8, 6, 4)[lod], tile_len=0.7, segments=(7, 4, 3)[lod], apex=False,
                  profile=lambda t, a: 1.0 + 0.18 * (1 - t) * cos(2 * a))

    def _twigs(self, canopy, rng, path, lod):
        end = path[-1]
        head = tangent(path, 0.95)
        n = (2, 2, 1)[lod]
        for k in range(n):
            tile = self.atlas.tiles[f"twigs_{rng.randint(0, 2)}"]
            size = self.height * rng.uniform(0.1, 0.16) * (1.35 if lod == 2 else 1.0)
            side = head.cross(UP)
            side = side.normalized() if side.length > 1e-4 else horizontal(rng.uniform(0, tau))
            d = (head + side * rng.uniform(-0.5, 0.5) + UP * rng.uniform(0.0, 0.4)).normalized()
            anchor = resample(path, rng.uniform(0.55, 0.85)) if k else end - head * 0.02
            canopy.card(anchor, d, side, size, size * tile.aspect, tile, bend=(0.0, 0.0),
                        flutter=(0.0, 0.0), rows=1 if lod else 2, thick=0.002, twist=rng.uniform(-1.2, 1.2),
                        face=side.cross(d))
