"""Creature Lab body core: options on the production masses and free-form extra masses."""

import numpy as np

from generators.paleo.flesh import UP, X, Body, _unit, blob, cone

BACK = np.array((0.0, 1.0, 0.0))


def tup(vector):
    return tuple(float(value) for value in vector)


class Core(Body):
    """The production body with lab options: whip tails, paws and hooves, landmark masses."""

    def tail_radius(self, fraction):
        base, tip = self.g["tail"]
        return tip + (base - tip) * (1.0 - fraction) ** self.g.get("tail_power", 1.0)

    def _digits(self, ball, tip, count, radius, bone, group, sign, splay, claw=True):
        """`feet` narrows the toe fan, drops or scales claws and caps toes with hooves."""
        feet = self.spec.get("feet")
        if not feet:
            return super()._digits(ball, tip, count, radius, bone, group, sign, splay, claw)
        fore = bone.startswith("finger") or bone.startswith("hand")
        splay = splay * feet.get("fore_splay" if fore else "hind_splay", feet.get("splay", 1.0))
        claws = feet.get("fore_claws" if fore else "hind_claws", feet.get("claws", 1.0))
        reach = tip - ball
        length = float(np.linalg.norm(reach))
        angles = np.linspace(-splay, splay, count) if count > 1 else [0.0]
        for angle in angles:
            outer = abs(angle) / max(splay, 1e-6)
            scale = 1.0 - feet.get("outer_short", 0.28) * outer
            rot = np.radians(angle) * sign
            direction = _unit(np.array((np.sin(rot) * np.linalg.norm(reach[:2]), reach[1] * np.cos(rot), reach[2])))
            end = ball + direction * length * scale
            self.add(cone(ball + direction * radius, end, radius, radius * feet.get("toe_taper", 0.75), (bone,),
                          group=group, aspect=(0.8, 1.0), cover="scale", k=0.4 * radius))
            if feet.get("hoof"):
                # A hoof: blunt horn cap wrapping the toe tip, no claw.
                self.add(blob(end + direction * radius * 0.25, (radius * 0.95, radius * 1.15, radius * 0.90),
                              (bone,), axis=tup(direction), group=group, cover="keratin", k=0.2 * radius,
                              tags={"claw": True}))
            elif claw and claws:
                self.add(cone(end - direction * radius * 0.3,
                              end + direction * radius * 1.6 * claws - UP * radius * 0.5 * claws,
                              radius * 0.62, radius * 0.12, (bone,), group=group, cover="keratin",
                              k=0.15 * radius, tags={"claw": True}))

    def landmark(self, name):
        sk = self.sk
        table = {"hip": sk.hip, "shoulder": sk.shoulder, "neck_base": sk.neck[0], "neck_mid": sk.neck[1],
                 "skull": sk.skull_base, "snout": sk.snout, "eye": sk.eye, "jaw_hinge": sk.jaw_hinge,
                 "jaw_tip": sk.jaw_tip, "tail_base": sk.tail[1], "tail_tip": sk.tail[-1],
                 "mid": (sk.hip + sk.shoulder) * 0.5}
        return np.asarray(table[name], float)

    def masses(self):
        """Free-form ellipsoids at skeleton landmarks: humps, dewlaps, rumps, pot bellies.

        Each entry: `at` landmark, `offset` (side, forward, up) in meters, `radii`
        (across, length, up), `bones`, optional `axis` of the length; `mirror` places one per
        side with the axis mirrored too.
        """
        for mass in self.spec["masses"]:
            side, forward, up = mass.get("offset", (0.0, 0.0, 0.0))
            signs = (1.0, -1.0) if mass.get("mirror") else (1.0,)
            for sign in signs:
                center = self.landmark(mass["at"]) + X * side * sign - BACK * forward + UP * up
                axis = np.asarray(mass.get("axis", (0.0, -1.0, 0.0)), float) * (sign, 1.0, 1.0)
                self.add(blob(center, mass["radii"], tuple(mass["bones"]), axis=tup(axis),
                              cover=mass.get("cover", self.cover), group=mass.get("group", "body"),
                              k=mass.get("k", 0.4 * min(mass["radii"])), tags=dict(mass.get("tags", {}))))
