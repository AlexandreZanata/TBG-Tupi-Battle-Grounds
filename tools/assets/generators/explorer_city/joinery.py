"""Reusable timber joints, sewn membranes, turned vessels and public furnishings."""

from math import cos, pi, sin, tau
from random import Random

from mathutils import Vector

from generators.outpost_kit.builder import OutpostBuilder

from . import surfaces


class Workshop(OutpostBuilder):
    def __init__(self, seed, lod=0):
        super().__init__()
        self.rng = Random(seed)
        self.lod = lod
        self.close = lod == 0
        self.middle = lod < 2

    def _map_uv(self, region, s, t):
        return surfaces.uv(region, s, t)

    def beam(self, a, b, radius=0.07, material="timber", end=None):
        self.post(
            a, b, radius, radius if end is None else end, material, sides=7 if self.close else 5, segments=1
        )

    def path(self, points, radius, material):
        # Rings bisect neighbouring segments so a curved rib has continuous surfaces.
        points = [Vector(p) for p in points]
        rings = []
        sides = 7 if self.close else 5
        for i, p in enumerate(points):
            axis = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
            ref = Vector((0, 1, 0)) if abs(axis.y) < 0.85 else Vector((1, 0, 0))
            a = axis.cross(ref).normalized()
            b = axis.cross(a).normalized()
            r = radius[i] if isinstance(radius, (list, tuple)) else radius
            rings.append(
                [p + r * (a * cos(tau * k / sides) + b * sin(tau * k / sides)) for k in range(sides)]
            )
        self.tube(rings, material)

    def turned(self, x, y, z, profile, material, sides=12, squash=1.0):
        n = max(5, sides - 2 * self.lod)
        self.tube(
            [
                [(x + cos(tau * i / n) * r, y + sin(tau * i / n) * r * squash, z + h) for i in range(n)]
                for h, r in profile
            ],
            material,
        )

    def footing(self, x, y, height=3.12):
        self.turned(x, y, 0, [(0.006, 0.24), (0.16, 0.27), (0.34, 0.20)], "stone", 8)
        self.beam((x, y, 0.22), (x, y, height), 0.14, "timber", 0.11)
        if self.middle:
            self.turned(x, y, height - 0.49, [(0, 0.147), (0.10, 0.147)], "rope", 8)
        if self.close:
            self.turned(x, y, 0.48, [(0, 0.146), (0.048, 0.146)], "bronze", 10)

    def frame(self, x, y, width, depth, front, back):
        for sign in (-1, 1):
            px = x + sign * width / 2
            self.footing(px, y - depth / 2, front)
            self.footing(px, y + depth / 2, back)
            self.beam((px, y - depth / 2, front - 0.12), (px, y + depth / 2, back - 0.12), 0.10)
            if self.middle:
                self.beam(
                    (px, y - depth / 2, front - 0.69),
                    (px - sign * 0.55, y - depth / 2, front - 0.13),
                    0.067,
                )
        for py, h in ((y - depth / 2, front), (y + depth / 2, back)):
            self.beam((x - width / 2 - 0.12, py, h - 0.12), (x + width / 2 + 0.12, py, h - 0.12), 0.12)

    def fabric(self, rows, material, thickness=0.055):
        """Piecewise ruled membrane with explicit top, underside and edge caps."""
        # A row spans one side of the sheet to the other.
        rings = []
        for left, right in rows:
            l, r = Vector(left), Vector(right)
            d = Vector((0, 0, -thickness))
            rings.append([l, r, r + d, l + d])
        self.tube(rings, material)

    def canopy(self, x, y, w, d, eave, rise, materials, angle=0, dip=0.14):
        # Horizontal canvas ribbons turn down beyond the ridge and hang lower at the centre seam.
        count = len(materials)
        for i, mat in enumerate(materials):
            a, b = x + w * (i / count - 0.5), x + w * ((i + 1) / count - 0.5)
            rows = []
            for t, z in (
                (-0.5, eave),
                (-0.25, eave + 0.43 * rise - dip),
                (0, eave + rise),
                (0.25, eave + 0.43 * rise - dip),
                (0.5, eave),
            ):
                py = y + d * t
                rows.append(((a, py, z + angle * t), (b, py, z + angle * t)))
            self.fabric(rows, mat, 0.075 if mat == "thatch" else 0.055)
            if self.middle and mat != "thatch":
                mid = (a + b) * 0.5
                self.prism(
                    [
                        (a, eave + angle * -0.5 - 0.02),
                        (b - 0.012, eave + angle * -0.5 - 0.02),
                        (b - 0.04, eave + angle * -0.5 - 0.21),
                        (mid, eave + angle * -0.5 - 0.32),
                        (a + 0.018, eave + angle * -0.5 - 0.19),
                    ],
                    y - d / 2 - 0.015,
                    y - d / 2 + 0.035,
                    mat,
                )
        self.beam((x - w / 2 - 0.045, y, eave + rise), (x + w / 2 + 0.045, y, eave + rise), 0.075)

    def table(self, x, y, w, d, h=0.91, mat="planks"):
        self.box((x, y, h - 0.085), (w, d, 0.17), mat)
        for dx in (-1, 1):
            for dy in (-1, 1):
                self.beam(
                    (x + dx * w * 0.38, y + dy * d * 0.34, 0.035),
                    (x + dx * w * 0.35, y + dy * d * 0.31, h),
                    0.081,
                )
        if self.middle:
            self.beam((x - w * 0.40, y, 0.31), (x + w * 0.40, y, 0.31), 0.055)
        return h

    def board(self, x, y, z, w, h, material="slate", notes=False):
        self.box((x, y, z), (w, 0.11, h), material)
        for px in (x - w / 2, x + w / 2):
            self.beam((px, y - 0.073, z - h / 2 - 0.08), (px, y - 0.073, z + h / 2 + 0.08), 0.06)
        self.box((x, y - 0.07, z + h / 2), (w + 0.22, 0.15, 0.12), "timber")
        if notes and self.middle:
            for i in range(4 if self.close else 2):
                xx = x - w * 0.34 + (i % 3) * w * 0.32
                zz = z + (1 if i % 2 else -1) * 0.08
                self.box((xx, y - 0.067, zz), (w * 0.20, 0.026, h * 0.48), "linen" if i != 2 else "ochre")

    def outline(self, profile):
        # Distant turned forms keep every other ring of their profile, always both ends.
        if self.middle:
            return profile
        return [p for i, p in enumerate(profile) if i % 2 == 0 or i == len(profile) - 1]

    def stand(self, x, y, top):
        # Three splayed feet and a centre pole carry a dressed form or a suit of armour.
        self.beam((x, y, 0.03), (x, y, top), 0.045)
        for i in range(3 if self.middle else 0):
            a = tau * i / 3 + pi / 2
            self.beam((x + 0.32 * cos(a), y + 0.32 * sin(a), 0.02), (x, y, 0.40), 0.03)

    def vessel(self, x, y, z, r, h, mat):
        self.turned(
            x,
            y,
            z,
            [
                (0, 0.62 * r),
                (0.13 * h, 0.88 * r),
                (0.46 * h, r),
                (0.75 * h, 0.91 * r),
                (0.88 * h, 0.67 * r),
                (0.94 * h, 0.71 * r),
                (h, 0.73 * r),
                (h + 0.004, 0.57 * r),
                (0.88 * h, 0.53 * r),
            ],
            mat,
            12,
        )
        if self.middle:
            self.turned(x, y, z + 0.885 * h, [(0, 0.535 * r), (0.008, 0.53 * r)], "pitch", 10)

    def lantern(self, x, y, z):
        self.beam((x, y, z + 0.22), (x, y, z + 0.55), 0.025, "bronze")
        self.turned(x, y, z, [(0, 0.09), (0.05, 0.15), (0.25, 0.12), (0.30, 0.075)], "amber", 8)
        for zz, rad in ((-0.008, 0.115), (0.26, 0.15)):
            self.turned(x, y, z + zz, [(0, rad), (0.068, rad * 0.72)], "bronze", 8)
        if self.close:
            for dx in (-0.12, 0.12):
                self.beam((x + dx, y, z + 0.045), (x + dx * 0.8, y, z + 0.27), 0.015, "bronze")

    def banner(self, x, y, z, w, h, mat):
        self.beam((x - w * 0.57, y, z + 0.025), (x + w * 0.57, y, z + 0.025), 0.044, "bronze")
        # Folded pennon: narrow neck, gathered centre, split swallow-tail.
        for i in range(3 if self.middle else 2):
            count = 3 if self.middle else 2
            a = x + w * (i / count - 0.5)
            b = x + w * ((i + 1) / count - 0.5)
            zz = z - h * (0.73 if i == 1 and count == 3 else 1.0)
            self.prism(
                [
                    (a, z),
                    (b - 0.004, z),
                    (b - 0.012, zz + 0.13),
                    ((a + b) * 0.5, zz),
                    (a + 0.009, zz + 0.13),
                ],
                y - 0.028 * i - 0.035,
                y - 0.028 * i + 0.009,
                mat,
            )

    def leaf(self, x, y, z, angle, length, width, tilt, material):
        # A folded blade with a raised midrib and bent, tapering tip.
        d = Vector((cos(angle), sin(angle), 0))
        s = Vector((-d.y, d.x, 0))
        o = Vector((x, y, z))
        rings = []
        for t, w in ((0, 0.025), (0.30, 0.69), (0.63, 1.0), (0.84, 0.65), (1, 0.018)):
            c = o + d * length * t + Vector((0, 0, tilt * t + length * 0.25 * sin(pi * t)))
            rings.append(
                [
                    c + s * width * w,
                    c + Vector((0, 0, width * w * 0.42 + 0.009)),
                    c - s * width * w,
                    c - Vector((0, 0, 0.017)),
                ]
            )
        self.tube(rings, material)

    def foliage(self, x, y, z, scale=1):
        count = (8, 6, 4)[self.lod]
        for i in range(count):
            a = tau * i / count + 0.36
            k = scale * (0.67 + 0.15 * sin(i * 3.2))
            self.leaf(
                x,
                y,
                z,
                a,
                k,
                0.13 * scale,
                scale * (0.24 + 0.18 * cos(i * 2.1)),
                "leaf" if i % 3 else "leaflight",
            )
        if self.close:
            self.beam((x, y, z), (x + 0.06, y, z + 0.92 * scale), 0.026, "leaf")
            self.leaf(
                x + 0.03, y, z + 0.53 * scale, 0.72, 0.32 * scale, 0.09 * scale, 0.34 * scale, "madder"
            )

    def crystal(self, x, y, z, r, h, material="quartz"):
        self.turned(x, y, z, [(0, r * 0.58), (0.16 * h, r), (0.72 * h, r * 0.82), (h, 0.018)], material, 6)
