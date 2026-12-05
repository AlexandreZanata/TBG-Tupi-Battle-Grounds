"""Parasaurolophus signature masses: the hollow nasal crest, the broad duck bill and hoofed mittens.

The crest is grown out of the skull: a laterally flattened tube that starts inside the
snout roof, rises over the eyes and sweeps back over the neck, smooth-unioned with the
skull so it reads as one bony mass. A narrow keel along its dorsal edge carries the
keratin rim the alpha shows darker. The forelimb digits are bound in a fleshy mitten
that ends in hooves, as in hadrosaurid trackways.
"""

import numpy as np

from generators.herbivore_mount.flesh import UP, MountBody, _unit, bezier, blob, cone


class ParasaurolophusBody(MountBody):
    FEATURES = ("neural_ridge", "cheeks", "duck_bill", "nostrils", "crest", "mittens")

    def crest(self):
        config, depth = self.spec["crest"], self.spec["head"]["depth"]
        control = [self.head_point(along, up) for along, up in config["path"]]
        path = bezier(control, config["samples"])
        radii = [radius * depth for radius in config["radii"]]
        forward, upward = self.head_frame()
        self.tube(path, radii, ("head",), "crest", aspect=config["aspect"], blend=0.55, up=upward)
        # Over the skull the crest is the skull roof itself: struts down to the roof fuse
        # the two into one bony silhouette; behind the skull base the tube is free.
        length = self.spec["head"]["length"]
        for point, radius in zip(path, radii):
            along = float(np.dot(point - self.sk.skull_base, forward)) / length
            if -0.05 < along < 0.62:
                roof = self.head_point(along, 0.30)
                self.add(cone(roof, point, radius * 0.95, radius * 0.9, ("head",), cover="crest",
                              aspect=config["aspect"], up=tuple(forward), k=radius * 0.5))
        # The rounded distal end of the tube.
        self.add(blob(path[-1], (radii[-1] * config["aspect"][1], radii[-1], radii[-1]), ("head",),
                      axis=_unit(path[-1] - path[-2]), up=tuple(upward), cover="crest", k=radii[-1] * 0.3))
        if config["rim"] > 0.0:
            # The keratin keel along the dorsal and rear edge, from above the eye to the tip.
            keel = []
            for index in range(1, len(path)):
                tangent = _unit(path[index] - path[index - 1])
                normal = _unit(upward - tangent * float(np.dot(upward, tangent)))
                keel.append(path[index] + normal * radii[index] * 0.78)
            keel_radii = [radius * config["rim"] for radius in radii[1:]]
            self.tube(keel, keel_radii, ("head",), "crest", aspect=(1.0, 0.8), blend=0.6, up=upward,
                      tags={"rim": True})

    def duck_bill(self):
        sk, h = self.sk, self.spec["head"]
        bill = self.spec["bill"]
        forward, upward = self.head_frame()
        depth, width, length = h["depth"], h["width"], h["length"]
        # The keratin sheathes the snout's front instead of hanging in front of it.
        upper = sk.snout - forward * length * 0.14 + upward * depth * 0.02
        self.add(blob(upper, (width * bill["width"] * 0.5 * 1.18, length * bill["length"] * 0.78,
                              depth * bill["depth"] * 0.80),
                      ("head",), axis=forward, up=tuple(upward), cover="keratin", k=depth * 0.10))
        # The flared oral margin: wider than the muzzle behind it, as a duck's bill.
        margin = sk.snout - forward * length * 0.04 - upward * depth * 0.10
        self.add(blob(margin, (width * bill["width"] * 0.5 * bill["flare"] * 1.32, length * bill["length"] * 0.62,
                               depth * 0.09), ("head",), axis=forward, up=tuple(upward), cover="keratin",
                      k=depth * 0.07))
        lower = sk.jaw_tip - forward * length * 0.05
        self.add(blob(lower, (width * bill["width"] * 0.5 * 1.10, length * bill["length"] * 0.66, depth * 0.13),
                      ("jaw",), group="jaw", axis=forward, up=tuple(upward), cover="keratin", k=depth * 0.08))

    def nostrils(self):
        """The long narial fossae on the muzzle, below the crest's base."""
        h = self.spec["head"]
        forward, _ = self.head_frame()
        for sign in (1.0, -1.0):
            center = self.head_point(0.70, 0.12, sign * h["width"] * 0.30)
            self.add(blob(center, (h["width"] * 0.07, h["length"] * 0.11, h["depth"] * 0.07), ("head",),
                          axis=forward, k=h["depth"] * 0.05, subtract=True))

    def mittens(self):
        """Digits II-IV bound in one fleshy pad over the hooves."""
        a3 = self.g["arm"][3]
        for side in ("l", "r"):
            joints = self.sk.arms[side]
            palm, tip = joints[3], joints[4]
            direction = _unit(tip - palm)
            center = palm + (tip - palm) * 0.45 + UP * a3 * 0.15
            self.add(blob(center, (a3 * 1.25, float(np.linalg.norm(tip - palm)) * 0.55, a3 * 0.82),
                          (f"finger_{side}", f"hand_{side}"), group=f"arm_{side}", axis=direction, k=a3 * 0.35))
