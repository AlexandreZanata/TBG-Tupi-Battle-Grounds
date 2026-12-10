"""Creature Lab head anatomy: mammal muzzles and ears, sabers, tusks, chin flanges, fleshy noses and trunks."""

from generators.paleo.flesh import UP, X, _unit, blob, cone

from .core import BACK, tup


class Heads:
    """Head features of `LabBody`; each reads its numbers from the spec key named in its docstring."""

    def muzzle(self):
        """Whisker pads, a bare nose, cheek arches, a brow and a chin on the reptile head base."""
        config = self.spec["muzzle"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        length, depth, width = h["length"], h["depth"], h["width"]
        pad = config.get("pad", 0.0)
        if pad:
            for sign in (1.0, -1.0):
                center = sk.snout - along * depth * config.get("pad_back", 0.30) + X * sign * width * 0.22 \
                    - up * depth * config.get("pad_drop", 0.10)
                self.add(blob(center, (depth * pad * 0.80, depth * pad * 1.05, depth * pad * 0.78), ("head",),
                              axis=tup(along), k=depth * pad * 0.5))
        nose = config.get("nose", 0.0)
        if nose:
            center = sk.snout - along * depth * nose * 0.35 + up * depth * config.get("nose_up", 0.10)
            self.add(blob(center, (width * nose * 0.85, depth * nose * 0.75, depth * nose * 0.62), ("head",),
                          axis=tup(along), cover="keratin", k=depth * nose * 0.35, tags={"bare": True}))
        cheek = config.get("cheek", 0.0)
        if cheek:
            for sign in (1.0, -1.0):
                center = sk.jaw_hinge + along * length * config.get("cheek_forward", 0.10) + up * depth * 0.22 \
                    + X * sign * width * 0.40
                self.add(blob(center, (depth * cheek * 0.50, length * 0.20, depth * cheek * 0.72), ("head",),
                              axis=tup(along), k=depth * cheek * 0.5))
        brow = config.get("brow", 0.0)
        if brow:
            center = sk.skull_base + along * length * config.get("brow_forward", 0.30) + up * depth * 0.34
            self.add(blob(center, (width * 0.40, length * 0.24, depth * brow), ("head",), axis=tup(along),
                          k=depth * 0.20))
        chin = config.get("chin", 0.0)
        if chin:
            center = sk.jaw_tip - along * length * 0.10 - up * depth * chin * 0.30
            self.add(blob(center, (width * 0.30, length * 0.14, depth * chin), ("jaw",), axis=tup(along),
                          group="jaw", k=depth * chin * 0.6))

    def ears(self):
        """Pinnae on the back of the skull: `round` cups or `point` blades."""
        config = self.spec["ears"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        length, depth, width = h["length"], h["depth"], h["width"]
        size = depth * config.get("size", 0.36)
        thin = max(self.length * 0.0085, size * 0.16)
        for sign in (1.0, -1.0):
            base = sk.skull_base + along * length * config.get("forward", 0.10) + up * depth * config.get("up", 0.30) \
                + X * sign * width * config.get("out", 0.34)
            # `rise` -1 hangs the ear down the neck (proboscideans) instead of standing it up.
            lean = _unit(up * config.get("rise", 1.0) + X * sign * config.get("splay", 0.45)
                         - along * config.get("back", 0.25))
            # The cup faces forward and out: thin along the skull, wide across the lean.
            facing = _unit(along + X * sign * 0.6)
            if config.get("shape", "round") == "point":
                self.add(cone(base - lean * size * 0.15, base + lean * size, size * config.get("width", 0.42),
                              size * 0.10, ("head",), aspect=(thin / (size * config.get("width", 0.42)), 1.0),
                              up=tup(facing), k=thin * 0.6, tags={"ear": True}))
            else:
                self.add(blob(base + lean * size * 0.45, (size * config.get("width", 0.46), size * 0.62, thin),
                              ("head",), axis=tup(lean), up=tup(facing), k=thin * 0.7, tags={"ear": True}))

    def saber_teeth(self):
        """Curved blade canines from the upper jaw: wide fore-aft, flat across, ivory."""
        config = self.spec["sabers"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth = h["depth"]
        length = depth * config["length"]
        root = depth * config.get("width", 0.11)
        flat = max(config.get("flat", 0.50), self.length * 0.0085 / root)
        for sign in (1.0, -1.0):
            base = sk.snout - along * depth * config.get("back", 0.45) + X * sign * h["width"] * config.get("out", 0.26) \
                - up * depth * config.get("drop", 0.22)
            mid = base - up * length * 0.55 - along * length * 0.02
            tip = mid - up * length * 0.45 - along * length * config.get("rake", 0.16)
            for a, b, r1, r2 in ((base + up * root * 0.9, mid, root, root * 0.78), (mid, tip, root * 0.78, root * 0.16)):
                self.add(cone(a, b, r1, r2, ("head",), aspect=(1.0, flat), cover="scute", k=root * 0.25,
                              tags={"ivory": True}))

    def jaw_flange(self):
        """Paired bony flanges under the chin that sheath the sabers (Thylacosmilus)."""
        config = self.spec["flange"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth, width = h["depth"], h["width"]
        drop = depth * config["length"]
        for sign in (1.0, -1.0):
            top = sk.jaw_tip - along * depth * config.get("back", 0.30) + X * sign * width * config.get("out", 0.20)
            self.add(cone(top, top - up * drop - along * drop * 0.10, depth * config.get("width", 0.16),
                          depth * config.get("width", 0.16) * 0.55, ("jaw",), group="jaw",
                          aspect=(1.0, 0.55), k=depth * config.get("width", 0.16) * 0.3))

    def proboscis(self):
        """Short fleshy nose hanging over the mouth (Macrauchenia: debated, kept short)."""
        config = self.spec["proboscis"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        depth = h["depth"]
        length = depth * config["length"]
        r0 = depth * config.get("width", 0.22)
        base = sk.snout - along * depth * 0.30 + up * depth * config.get("up", 0.16)
        mid = base + along * length * 0.35 - up * length * 0.30
        tip = mid + along * length * 0.10 - up * length * 0.55
        self.add(cone(base, mid, r0, r0 * 0.86, ("head",), cover=self.cover, k=r0 * 0.5))
        self.add(cone(mid, tip, r0 * 0.86, r0 * 0.62, ("head",), cover=self.cover, k=r0 * 0.4))
        self.add(blob(tip - up * r0 * 0.25, (r0 * 0.60, r0 * 0.55, r0 * 0.40), ("head",), cover="keratin",
                      k=r0 * 0.25, tags={"bare": True}))

    def long_trunk(self):
        """A proboscidean trunk hanging from the face toward the ground (`long_trunk`).

        `path` is (share of length, forward lean) per section; a negative lean curls the tip back.
        """
        config = self.spec["long_trunk"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        radius = config["radius"]
        point = sk.snout - along * h["length"] * config.get("back", 0.10) + up * h["depth"] * config.get("up", 0.0)
        path = config.get("path", ((0.22, 0.60), (0.30, 0.14), (0.28, 0.0), (0.20, -0.28)))
        taper = config.get("taper", 0.62)
        for order, (share, lean) in enumerate(path):
            direction = _unit(-BACK * lean - UP)
            end = point + direction * config["length"] * share
            r0 = radius * (1.0 - taper * order / len(path))
            r1 = radius * (1.0 - taper * (order + 1) / len(path))
            self.add(cone(point, end, r0, r1, ("head",), cover=self.cover, k=r0 * 0.5))
            point = end
        self.add(blob(point, (r1 * 0.85, r1 * 0.85, r1 * 0.60), ("head",), cover="keratin", k=r1 * 0.3,
                      tags={"bare": True}))

    def tusks(self):
        """Upper tusks beside the trunk base: forward and down, then sweeping up (`tusks`), ivory."""
        config = self.spec["tusks"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        length, radius = config["length"], config["radius"]
        dip, splay = config.get("dip", 0.35), config.get("splay", 0.14)
        for sign in (1.0, -1.0):
            base = sk.snout - along * h["length"] * config.get("back", 0.22) \
                + X * sign * h["width"] * config.get("out", 0.30) - up * h["depth"] * config.get("drop", 0.25)
            mid = base + _unit(-BACK - UP * dip + X * sign * splay) * length * 0.55
            tip = mid + _unit(-BACK - UP * (dip - config.get("curve", 0.55)) + X * sign * splay * 0.4) * length * 0.45
            for a, b, r0, r1 in ((base - _unit(mid - base) * radius, mid, radius, radius * 0.80),
                                 (mid, tip, radius * 0.80, radius * 0.22)):
                self.add(cone(a, b, r0, r1, ("head",), cover="scute", k=radius * 0.25, tags={"ivory": True}))
