"""Creature Lab display and limb anatomy: pterosaur wings and sails, folded plumage, tufts and manual claws."""

import numpy as np

from generators.paleo.flesh import UP, X, _unit, blob, cone
from generators.sculpt.sdf import Prim

from .core import BACK, tup


class Display:
    """Display features of `LabBody`."""

    def tail_tuft(self):
        """Hair tuft at the tail tip."""
        config = self.spec["tuft"]
        tip, before = self.sk.tail[-1], self.sk.tail[-2]
        along = _unit(tip - before)
        size = config["size"]
        self.add(blob(tip + along * size * 0.5, (size * 0.42, size, size * 0.50), (f"tail_{len(self.sk.tail) - 1:02d}",),
                      axis=tup(along), cover=self.cover, k=size * 0.3))

    def wing_fingers(self):
        """Folded wings: the wing finger rises from the knuckle past the elbow, membrane furled behind it."""
        config = self.spec["wings"]
        thin = self.length * 0.0085
        for side, sign in (("l", 1.0), ("r", -1.0)):
            shoulder, elbow, wrist, palm = self.sk.arms[side][:4]
            knuckle = palm + UP * config.get("knuckle_up", 0.02)
            rise = np.radians(config.get("rise", 58.0))
            direction = _unit(BACK * np.cos(rise) + UP * np.sin(rise) + X * sign * config.get("out", 0.06))
            tip = knuckle + direction * config["finger"]
            radius = config.get("spar", 0.016)
            mid = knuckle + (tip - knuckle) * 0.5
            self.add(cone(knuckle, mid, radius * 1.25, radius, (f"hand_{side}", f"forearm_{side}"),
                          group=f"arm_{side}", cover=self.cover, k=radius * 0.6, tags={"membrane": True}))
            self.add(cone(mid, tip, radius, radius * 0.55, (f"forearm_{side}", f"upperarm_{side}"),
                          group=f"arm_{side}", cover=self.cover, k=radius * 0.6, tags={"membrane": True}))
            # Furled membrane: a narrow blade hanging behind the spar toward the elbow and flank.
            chord = config.get("chord", 0.10)
            inward = _unit(np.cross(direction, X * sign))
            inward = inward if np.dot(inward, elbow - mid) > 0 else -inward
            for share, width in ((0.30, 0.7), (0.58, 1.0), (0.84, 0.6)):
                at = knuckle + (tip - knuckle) * share + inward * chord * width * 0.55
                self.add(blob(at, (max(thin, chord * 0.10), config["finger"] * 0.17, chord * width * 0.60),
                              (f"forearm_{side}", f"upperarm_{side}"), group=f"arm_{side}", axis=tup(direction),
                              up=tup(inward), cover=self.cover, k=thin * 0.8, tags={"membrane": True}))

    def sail_crest(self):
        """One continuous membrane between the front spar and occipital prong."""
        config = self.spec["crest"]
        head = self.spec["head"]
        along, up = self.head_frame()
        height = config["height"]
        half_thickness = height * config["thick"]
        bevel = half_thickness * 0.66
        front = self.sk.skull_base + along * head["length"] * config["front"]
        rear = self.sk.skull_base + along * head["length"] * config["rear"]
        root_lift = up * head["depth"] * 0.26
        front += root_lift
        rear += root_lift
        # Sink the weld into the skull so a shallow contact cannot leave an edge seam.
        inset = UP * config["root_inset"]
        points = [front - inset]
        outline = config["outline"]
        for angle, reach in outline:
            t = (outline[0][0] - angle) / (outline[0][0] - outline[-1][0])
            anchor = front + (rear - front) * t
            lean = np.radians(angle)
            points.append(anchor + (-along * np.cos(lean) + up * np.sin(lean)) * (height * reach - bevel))
        points.append(rear - inset)
        # The profile runs counterclockwise in Blender's sagittal plane.
        area = sum(p[1] * q[2] - q[1] * p[2] for p, q in zip(points, points[1:] + points[:1]))
        if area < 0:
            points.reverse()
        self.add(Prim("sheet", tup(self.sk.skull_base), r1=half_thickness - bevel,
                      outline=tuple(tup(point[1:]) for point in points), bevel=bevel,
                      bones=("head",), k=config["root_blend"],
                      tags={"display": True, "cover": "scute"}))

    def beak_keel(self):
        """Dentary keel under the lower jaw and a deeper down-turned beak tip (tapejarids)."""
        config = self.spec["keel"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth, length = h["depth"], h["length"]
        size = depth * config.get("size", 0.34)
        thin = max(self.length * 0.0085, size * 0.25)
        front = sk.jaw_tip - along * length * config.get("back", 0.10)
        rear = front - along * length * config.get("span", 0.30)
        # A keel: deepest near the front, tapering back along the jaw.
        self.add(cone(front - up * size * 0.45, rear - up * size * 0.10, size * 0.60, size * 0.22, ("jaw",),
                      group="jaw", aspect=(1.0, thin / (size * 0.60)), cover="keratin", k=thin * 0.7))

    def plumage(self):
        """Wings folded flat on the flank, a tail-tip fan and a nape crest (replaces `feathers` in the lab)."""
        config = self.spec["plumage"]
        thin = self.length * 0.0085
        wing = config["wing"]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            shoulder, elbow, wrist, palm = self.sk.arms[side][:4]
            start = shoulder + BACK * wing * 0.10 - UP * wing * config.get("drop", 0.10)
            level = np.array((0.0, start[1] + wing * 0.35, start[2]))
            flank = self.surface(level, X * sign)
            x = sign * (abs(flank[0]) + thin * 0.6)
            start = np.array((x, start[1], start[2]))
            tip = np.array((x * 0.92, start[1] + wing, start[2] - wing * config.get("sag", 0.10)))
            depth = wing * config.get("depth", 0.20)
            self.add(cone(start, tip, depth, depth * 0.22, (f"arm_{side}", "spine_02", "spine_01"),
                          group=f"arm_{side}", root=True, aspect=(1.0, max(thin / depth, 0.16)), cover="feather",
                          k=thin * 0.8, tags={"vane": True}))
        fan = config.get("tail_fan", 0.0)
        if fan:
            points = self.sk.tail
            for index, width in ((len(points) - 4, 0.50), (len(points) - 3, 0.85), (len(points) - 2, 1.0)):
                center = (points[index] + points[index + 1]) * 0.5
                along = _unit(points[index + 1] - points[index])
                span = float(np.linalg.norm(points[index + 1] - points[index]))
                self.add(blob(center, (fan * 0.5 * width, span * 0.70, max(fan * 0.05, thin)),
                              (f"tail_{index + 1:02d}",), axis=tup(along), cover="feather", k=fan * 0.08,
                              tags={"vane": True}))
        crest = config.get("crest", 0.0)
        if crest:
            for share in (0.15, 0.55, 0.95):
                center = self.sk.neck[1] + (self.sk.neck[2] - self.sk.neck[1]) * share \
                    + UP * self.g["neck"][1] * 0.80 + BACK * crest * 0.3
                self.add(blob(center, (max(crest * 0.22, thin), crest * 1.0, crest * 0.40), ("neck_02", "head"),
                              cover="feather", k=crest * 0.4))

    def hand_claws(self):
        """Recurved killing claws on the inner fingers (megaraptorans, Herrerasaurus)."""
        config = self.spec["hand_claws"]
        a3 = self.g["arm"][3]
        for side, sign in (("l", 1.0), ("r", -1.0)):
            wrist, palm = self.sk.arms[side][2], self.sk.arms[side][3]
            direction = _unit(palm - wrist)
            hook = _unit(np.cross(direction, X * sign))
            hook = hook if hook[1] > 0 else -hook  # the claw recurves toward the body
            for order, size in enumerate(config["sizes"]):
                base = palm - X * sign * a3 * (0.9 - 1.1 * order) + direction * a3 * 0.4
                length = a3 * size
                mid = base + direction * length * 0.55 - hook * length * 0.10
                tip = mid + direction * length * 0.30 + hook * length * 0.42
                self.add(cone(base, mid, a3 * 0.95, a3 * 0.60, (f"hand_{side}",), group=f"arm_{side}",
                              aspect=(1.0, 0.6), cover="keratin", k=a3 * 0.3, tags={"claw": True}))
                self.add(cone(mid, tip, a3 * 0.60, a3 * 0.10, (f"hand_{side}",), group=f"arm_{side}",
                              aspect=(1.0, 0.6), cover="keratin", k=a3 * 0.2, tags={"claw": True}))
