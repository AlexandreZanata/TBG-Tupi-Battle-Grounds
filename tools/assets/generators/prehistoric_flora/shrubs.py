"""Shared multi-stemmed shrub grower for the Seamless Frontier shrub families.

A species module supplies a `FORM` (habit numbers) and the painted atlas; the grower lays
out woody stems from a common root crown, forks them into branches, sets foliage-spray
cards at every tip and along the outer branches, and (for snowy ground) rests snow
pillows on the upper branches. Stems may zig-zag (thorn scrub) and the crown may be
flattened (wind-pruned or browsed tops).
"""

from math import cos, pi, sin, tau
from random import Random

from mathutils import Vector

from . import weathering as wx
from .geometry import PlantMesh
from .growth import UP, arc, direction, horizontal, lerp, resample, tangent

DEFAULT_FORM = {
    "stems": (5, 9),            # woody stems from the root crown
    "spread": (0.15, 0.75),     # stem lean from vertical, radians (inner, outer)
    "reach": (0.75, 1.0),       # stem length as a fraction of the height
    "forks": (2, 3),            # branches per stem
    "fork_len": (0.35, 0.55),   # branch length as a fraction of its stem
    "zigzag": 0.0,              # alternating kinks per node (thorn scrub)
    "radius": 0.022,            # stem base radius per metre of height
    "flat_top": 0.0,            # 0 = rounded crown, 1 = table-flat top
    "creep": 0.0,               # 1 = stems run along the ground first (dwarf shrubs)
    "card": (0.28, 0.4),        # spray card length as a fraction of the height
    "cards_per_tip": (2, 3),
    "fill": 2,                  # extra cards along each branch
    "tiles": ("spray_0", "spray_1", "spray_2"),
    "card_up": 0.45,            # upward bias of the spray direction
    "card_droop": 0.25,
    "bend_base": 0.15,          # wind weight where the foliage starts
}


class ShrubPlant:
    """Seeded shrub skeleton shared by every LOD."""

    def __init__(self, shape, seed, atlas, form):
        f = {**DEFAULT_FORM, **form}
        self.form = f
        rng = Random(seed)
        self.atlas = atlas
        self.shape = shape
        h = self.height = shape["height_m"]
        w = shape["width_scale"]
        self.width = w
        count = int(rng.uniform(*f["stems"]) * (0.8 + 0.3 * shape["density"]))
        self.stems = []
        az = rng.uniform(0, tau)
        for i in range(count):
            az += 2.39996 + rng.uniform(-0.3, 0.3)
            outer = rng.random()
            lean = lerp(f["spread"][0], f["spread"][1], outer) * (0.85 + 0.3 * w)
            length = h * rng.uniform(*f["reach"]) * lerp(1.0, 0.85, outer) / max(cos(lean * 0.6), 0.4)
            start = horizontal(az) * h * 0.03 * rng.random() - UP * 0.05
            if f["creep"]:
                pts = self._creeper(rng, start, az, length * lerp(0.45, 1.0, outer))
            else:
                pts = arc(start, direction(az, pi / 2 - lean), length, gravity=0.35 * shape["curvature"] * outer,
                          lift=0.15 * (1 - outer), count=7, wobble=0.12 * length, rng=rng)
                if f["zigzag"]:
                    pts = self._zigzag(rng, pts, f["zigzag"])
            pts = [self._flatten(p) for p in pts]
            r0 = h * f["radius"] * rng.uniform(0.75, 1.15)
            forks = []
            for k in range(rng.randint(*f["forks"])):
                t = rng.uniform(0.35, 0.85)
                anchor = resample(pts, t)
                head = tangent(pts, t)
                side = horizontal(az + (pi / 2 if k % 2 else -pi / 2) + rng.uniform(-0.4, 0.4))
                d = (head * 0.65 + side * 0.55 + UP * (0.15 + 0.3 * (1 - f["flat_top"]))).normalized()
                bl = length * rng.uniform(*f["fork_len"]) * (1.15 - 0.5 * t)
                bpts = arc(anchor, d, bl, gravity=0.3 * shape["curvature"], count=5, wobble=0.15 * bl, rng=rng)
                if f["zigzag"]:
                    bpts = self._zigzag(rng, bpts, f["zigzag"])
                forks.append({"t": t, "pts": [self._flatten(p) for p in bpts], "r": r0 * (1 - 0.6 * t) * 0.7})
            self.stems.append({"az": az, "pts": pts, "r": r0, "forks": forks, "outer": outer,
                               "seed": rng.randrange(1 << 30)})
        self.trunk = (0.0, 0.0)

    def _flatten(self, p):
        """Wind-pruned or browsed crowns: squash everything above the table height."""
        flat = self.form["flat_top"]
        if not flat:
            return p
        table = self.height * 0.82
        if p.z <= table:
            return p
        return Vector((p.x * (1 + 0.25 * flat), p.y * (1 + 0.25 * flat), table + (p.z - table) * (1 - 0.8 * flat)))

    def _zigzag(self, rng, pts, amount):
        out = [pts[0]]
        for i, p in enumerate(pts[1:], 1):
            d = (pts[i] - pts[i - 1])
            side = d.cross(UP)
            side = side.normalized() if side.length > 1e-5 else Vector((1, 0, 0))
            out.append(p + side * d.length * amount * (1 if i % 2 else -1) * rng.uniform(0.6, 1.0))
        return out

    def _creeper(self, rng, start, az, length):
        """Dwarf-shrub stem: runs out along the ground, then turns up at its tip."""
        pts = [start]
        turn = rng.uniform(0.05, 0.55)
        for j in range(1, 8):
            f = j / 7
            a = az + 0.35 * sin(f * 3.0 + az)
            z = 0.02 + self.height * 0.6 * max(0.0, f - turn) ** 1.3 / (1 - turn) + 0.03 * sin(f * 7 + az)
            pts.append(horizontal(a) * length * f * 0.95 + UP * z + start)
        return pts

    # Mesh ------------------------------------------------------------------------------------
    def mesh(self, lod):
        wood, canopy = PlantMesh(), PlantMesh()
        f = self.form
        sides = (6, 5, 4)[lod]
        bend0 = f["bend_base"]
        for stem in self.stems:
            pts, r0 = stem["pts"], stem["r"]
            n = len(pts)
            rr = [max(r0 * (1 - 0.8 * i / (n - 1)), 0.004) for i in range(n)]
            bends = [bend0 * (i / (n - 1)) ** 1.5 for i in range(n)]
            wood.tube(pts, rr, bends, sides, tile_len=0.5, segments=(6, 4, 3)[lod], apex=True)
            if lod < 2:
                for fork in stem["forks"]:
                    bp = fork["pts"]
                    m = len(bp)
                    b0 = bend0 * fork["t"] ** 1.5
                    wood.tube(bp, [max(fork["r"] * (1 - 0.85 * i / (m - 1)), 0.003) for i in range(m)],
                              [lerp(b0, bend0 + 0.2, i / (m - 1)) for i in range(m)], (4, 3)[lod],
                              segments=(4, 3)[lod], apex=True)
            self._foliage(canopy, stem, lod)
        return wood, canopy

    def _foliage(self, canopy, stem, lod):
        f = self.form
        rng = Random(stem["seed"])
        h = self.height
        centre = Vector((0.0, 0.0, h * 0.35))
        paths = [(stem["pts"], 0.0)] + [(fork["pts"], fork["t"]) for fork in stem["forks"]]
        keep = (1.0, 0.6, 0.35)[lod]
        rows = (2, 2, 1)[lod]
        cards = []
        for path, t0 in paths:
            for k in range(rng.randint(*f["cards_per_tip"])):
                cards.append((path, rng.uniform(0.82, 1.0) if k == 0 else rng.uniform(0.6, 0.95), t0))
            for k in range(f["fill"]):
                cards.append((path, rng.uniform(0.35, 0.7), t0))
        for i, (path, t, t0) in enumerate(cards):
            if int((i + 1) * keep) == int(i * keep):
                rng.random()
                continue
            anchor = resample(path, t)
            head = tangent(path, t)
            out = anchor - centre
            out = out.normalized() if out.length > 1e-4 else UP.copy()
            d = (head * 0.5 + out * 0.5 + UP * f["card_up"] * rng.uniform(0.5, 1.2)).normalized()
            side = d.cross(UP)
            side = side.normalized() if side.length > 1e-4 else horizontal(rng.uniform(0, tau))
            tile = self.atlas.tiles[f["tiles"][rng.randrange(len(f["tiles"]))]]
            length = h * rng.uniform(*f["card"]) * (1.0 + 0.25 * lod)
            bend = f["bend_base"] + 0.2 * t
            canopy.card(anchor - d * length * 0.15, d, side, length, length * tile.aspect * (1.0 + 0.1 * lod), tile,
                        bend=(bend, 1.0), flutter=(0.1, 0.9), droop=f["card_droop"] * rng.uniform(0.5, 1.2),
                        twist=rng.uniform(-0.6, 0.6), cup=0.1, outward=centre - UP * h * 0.3, soft=0.5, rows=rows,
                        thick=0.002, face=(out + UP).normalized())

    def snow(self, canopy, amount, lod):
        """Snow pillows along the upper, flatter branch runs and a cap over the root crown."""
        if amount <= 0.0 or lod == 2:
            return
        tile = self.atlas.tiles["snow"]
        h = self.height
        for stem in self.stems[:: (1, 2)[lod]]:
            pts = stem["pts"]
            run = [p + UP * (stem["r"] * 0.8) for p in pts[2:6]]
            widths = [max(stem["r"] * 2.2, 0.035) * (1 - 0.25 * j) for j in range(len(run))]
            thick = [0.03 * amount + 0.01] * len(run)
            wx.pillow(canopy, run, widths, thick, tile, [self.form["bend_base"]] * len(run), sides=(6, 5)[lod])
        wx.dome(canopy, (0, 0, 0), h * 0.28 * self.width, h * 0.1 * amount + 0.03, tile, sides=(9, 7)[lod],
                rings=(3, 2)[lod], sink=0.03, phase=0.7)
