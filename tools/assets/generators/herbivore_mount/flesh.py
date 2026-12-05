"""Shared masses of the ridden ornithischians: the ADR-0042 body with hooves, a level saddle back and beaks.

`MountBody` extends the Prehistoric Wildlife body (`generators.paleo.flesh.Body`):
hadrosaurs and ceratopsians walk on blunt, hoof-like unguals instead of claws; tall
neural spines over the trunk give a back that is level under the saddle; and the
species add their signature anatomy (crest, horns, frill, beak) as methods listed in
`FEATURES`, which run after the base body so surface features march against it.
Every keratin mass carries `cover="keratin"`, horn sheaths `cover="horn"`, the crest
`cover="crest"` and the frill `cover="frill"`; `shading.paint_cover` bakes them.
"""

from math import cos, radians, sin

import numpy as np

from generators.paleo.flesh import UP, X, Body, _unit, blob, cone

FORWARD = np.array((0.0, -1.0, 0.0))


def bezier(points, count):
    """`count` samples of the Bezier curve through control `points` (de Casteljau)."""
    points = [np.asarray(point, float) for point in points]
    samples = []
    for t in np.linspace(0.0, 1.0, count):
        level = points
        while len(level) > 1:
            level = [a + (b - a) * t for a, b in zip(level, level[1:])]
        samples.append(level[0])
    return samples


class MountBody(Body):
    """A ridden quadruped ornithischian; subclasses name their feature methods in `FEATURES`."""

    FEATURES = ()

    def head_point(self, along, up, across=0.0):
        """A point in the skull frame: `along` (head lengths forward of the skull base), `up` (depths)."""
        h = self.spec["head"]
        forward, upward = self.head_frame()
        return self.sk.skull_base + forward * along * h["length"] + upward * up * h["depth"] + X * across

    def tube(self, path, radii, bones, cover, aspect=(1.0, 1.0), blend=0.35, group="body", tags=None, up=None):
        """Cones along a sampled path; `radii` per sample; the first joint blends widest into the body."""
        for index, (a, b) in enumerate(zip(path, path[1:])):
            r1, r2 = radii[index], radii[index + 1]
            k = (blend if index == 0 else 0.12) * max(r1, r2)
            options = {"tags": dict(tags or {})}
            if up is not None:
                options["up"] = tuple(float(v) for v in up)
            self.add(cone(a, b, r1, r2, bones, group=group, cover=cover, aspect=aspect, k=k, **options))

    # -- trunk, tail and saddle back ------------------------------------------------
    def trunk(self):
        """The base trunk, with the gut optionally centered nearer the hips (`girth.belly_center`,
        a share of hip to shoulder) so a ceratopsian's withers stay narrow enough to straddle."""
        center = self.g.get("belly_center")
        if center is None:
            return super().trunk()
        sk, g = self.sk, self.g
        hip, shoulder = sk.hip, sk.shoulder
        axis = _unit(shoulder - hip)
        span = float(np.linalg.norm(shoulder - hip))
        w, l, d = g["hip"]
        self.add(blob(hip + axis * l * 0.10 - UP * d * 0.50, (w, l, d), ("pelvis", "spine_01"), axis=axis,
                      cover=self.cover, k=0.4 * d))
        bw, bd, drop = g["belly"]
        self.add(blob(hip + (shoulder - hip) * center - UP * (bd * 0.62 + drop), (bw, span * 0.50, bd),
                      ("spine_01", "pelvis", "spine_02"), axis=axis, cover=self.cover, k=0.45 * bd))
        cw, cl, cd = g["chest"]
        self.add(blob(hip + (shoulder - hip) * 0.86 - UP * cd * 0.55, (cw, cl, cd), ("spine_02", "spine_01"),
                      axis=axis, cover=self.cover, k=0.4 * cd))
        self.add(cone(hip, shoulder, g["back"], g["back"] * 0.92, ("pelvis", "spine_01", "spine_02"),
                      aspect=(0.8, 1.15), cover=self.cover, k=0.5 * g["back"]))
        return None

    def tail(self):
        """A deep tail whose extra depth hangs below the vertebrae (chevrons), so its top
        continues the line of the back instead of rising over the hips."""
        points = self.sk.tail
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        total = lengths[-1]
        aspect = self.g.get("tail_aspect", (1.0, 1.0))

        def low(point, radius):
            return point - UP * radius * (aspect[0] - 1.0) * 0.9

        radii = [self.tail_radius(length / total) for length in lengths]
        base = radii[0]
        start = self.sk.hip - UP * base * 0.35 + FORWARD * base
        self.add(cone(low(start, base * 1.1), low(points[1], radii[1]), base * 1.1, radii[1], ("pelvis", "tail_01"),
                      aspect=aspect, cover=self.cover, k=0.3 * base))
        for index in range(len(points) - 1):
            bone = f"tail_{index + 1:02d}"
            neighbors = (bone,) if index == 0 else (bone, f"tail_{index:02d}")
            self.add(cone(low(points[index], radii[index]), low(points[index + 1], radii[index + 1]), radii[index],
                          radii[index + 1], neighbors, aspect=aspect, cover=self.cover, k=0.10 * radii[index]))

    def legs(self):
        """The base legs plus the caudofemoral muscles that blend the thighs into the tail base."""
        super().legs()
        t0 = self.g["thigh"][0]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            hip = self.sk.legs[side][0]
            self.add(cone(self.sk.tail[1] + X * sign * t0 * 0.30 - UP * t0 * 0.25, hip - UP * t0 * 0.2,
                          t0 * 0.62, t0 * 0.88, ("tail_01", "pelvis", f"thigh_{side}"), group=f"leg_{side}",
                          root=True, cover=self.cover, k=0.6 * t0))

    def neural_ridge(self):
        """Tall neural spines: the dorsal line stays level from the hip over the saddle station."""
        ridge = self.spec["ridge"]
        sk = self.sk
        span = sk.shoulder - sk.hip
        center = sk.hip + span * ridge["center"]
        top = max(sk.hip[2], center[2]) + ridge["lift"]
        center = np.array((0.0, center[1], top - ridge["height"]))
        length = float(np.linalg.norm(span)) * ridge["length"]
        self.add(blob(center, (ridge["width"], length, ridge["height"]), ("spine_01", "pelvis", "spine_02"),
                      axis=FORWARD, cover=self.cover, k=ridge["height"] * 0.8))

    # -- hooves --------------------------------------------------------------------
    def _digits(self, ball, tip, count, radius, bone, group, sign, splay, claw=True):
        """Toes or fingers ending in a blunt, flattened hoof whose sole meets the ground."""
        del claw
        reach = tip - ball
        length = float(np.linalg.norm(reach))
        angles = np.linspace(-splay, splay, count) if count > 1 else [0.0]
        for angle in angles:
            outer = abs(angle) / max(splay, 1e-6)
            scale = 1.0 - 0.22 * outer
            turn = radians(angle) * sign
            direction = _unit(np.array((sin(turn) * float(np.linalg.norm(reach[:2])), reach[1] * cos(turn), reach[2])))
            end = ball + direction * length * scale
            self.add(cone(ball + direction * radius * 0.5, end, radius * 1.05, radius * 0.92, (bone,), group=group,
                          aspect=(0.72, 1.18), k=0.45 * radius))
            self.add(blob(end + direction * radius * 0.30 - UP * radius * 0.08,
                          (radius * 1.22, radius * 1.0, radius * 0.66), (bone,), group=group, axis=direction,
                          cover="keratin", k=0.25 * radius, tags={"hoof": True}))

    # -- shared head parts -----------------------------------------------------------
    def cheeks(self, width=0.50, depth=0.30, along=0.30):
        """Heavy jaw muscles behind the tooth row, as every ornithischian chewer has."""
        h = self.spec["head"]
        center = self.head_point(along, -0.20)
        forward, _ = self.head_frame()
        self.add(blob(center, (h["width"] * width, h["length"] * 0.16, h["depth"] * depth), ("head", "jaw"),
                      axis=forward, k=h["depth"] * 0.18))

    def build(self):
        super().build()
        for name in self.FEATURES:
            getattr(self, name)()
        return self.prims
