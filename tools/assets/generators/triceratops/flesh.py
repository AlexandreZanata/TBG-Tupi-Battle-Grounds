"""Triceratops signature masses: the deep ceratopsian skull, parrot beak, horns and solid frill.

The skull replaces the generic ADR-0042 head: a deep, narrow snout to the rostral bone,
a nasal boss, flaring jugals that make the face a triangle from the front, and a
braincase that carries the frill. Brow and nasal horns are keratin sheaths over a rugose
bony base (`cover="horn"`, with their base-to-tip share in `tags["horn"]` for the paint).
The frill is one solid plate tilted up and back over the neck, with a thick margin and
triangular epoccipitals around it; worn forms blunt their horn tips.
"""

from math import cos, radians, sin

import numpy as np

from generators.herbivore_mount.flesh import UP, X, MountBody, _unit, bezier, blob, cone


class TriceratopsBody(MountBody):
    FEATURES = ("neural_ridge", "beak", "frill", "horns", "epijugals")

    def head(self):
        sk, h = self.sk, self.spec["head"]
        forward, upward = self.head_frame()
        length, depth, width = h["length"], h["depth"], h["width"]
        up = tuple(upward)
        # Braincase and squamosal block behind the orbits.
        self.add(blob(self.head_point(0.20, 0.04), (width * 0.50, length * 0.27, depth * 0.46), ("head",),
                      axis=forward, up=up, k=0.25 * depth))
        # The deep, narrow snout.
        self.add(cone(self.head_point(0.30, 0.02), self.head_point(0.88, -0.04), depth * 0.44, depth * 0.20,
                      ("head",), aspect=(1.0, width / depth * 0.62), up=up, k=0.20 * depth))
        self.add(blob(self.head_point(0.72, 0.20), (width * 0.17, length * 0.17, depth * 0.17), ("head",),
                      axis=forward, up=up, k=0.12 * depth))
        for sign in (1.0, -1.0):
            self.add(blob(self.head_point(0.36, -0.20, sign * width * 0.30), (width * 0.22, length * 0.17, depth * 0.27),
                          ("head", "jaw"), axis=forward, up=up, k=0.16 * depth))
        jaw_r1, jaw_r2 = depth * 0.24, depth * 0.12
        self.add(cone(sk.jaw_hinge, sk.jaw_tip, jaw_r1, jaw_r2, ("jaw",), group="jaw",
                      aspect=(1.0, width / depth * 0.72), up=up, k=0.12 * depth))
        corner = sk.jaw_hinge + (sk.jaw_tip - sk.jaw_hinge) * 0.42
        corner = corner + upward * (jaw_r1 + (jaw_r2 - jaw_r1) * 0.42) * 0.85
        self.mouth = (corner, sk.jaw_tip + upward * jaw_r2 * 0.9 + forward * jaw_r2 * 0.6)
        radius = h["eye_radius"]
        for sign in (1.0, -1.0):
            center = sk.eye + X * sign * width * 0.40
            self.add(blob(center, (radius * 0.75, radius, radius), ("head",), k=radius * 0.6, tags={"eye": sign}))
            self.add(blob(center + UP * radius * 0.95 - X * sign * radius * 0.2,
                          (radius * 1.0, radius * 1.7, radius * 0.6), ("head",), axis=forward, k=radius * 0.7))

    def beak(self):
        """The hooked rostral over the predentary: a parrot-like keratin beak."""
        depth = self.spec["head"]["depth"]
        forward, upward = self.head_frame()
        control = [self.head_point(0.74, 0.12), self.head_point(1.02, 0.06), self.head_point(1.10, -0.26)]
        path = bezier(control, 6)
        width = self.spec["head"]["width"] / depth
        self.tube(path, [depth * r for r in (0.20, 0.18, 0.15, 0.11, 0.065, 0.02)], ("head",), "keratin",
                  aspect=(1.0, width * 0.45), blend=0.5, up=upward)
        sk = self.sk
        self.add(cone(sk.jaw_tip - forward * depth * 0.30, sk.jaw_tip + forward * depth * 0.10 + upward * depth * 0.06,
                      depth * 0.13, depth * 0.04, ("jaw",), group="jaw", aspect=(1.0, width * 0.55), up=tuple(upward),
                      cover="keratin", k=depth * 0.05))

    def _horn(self, config, sign, bones=("head",)):
        h = self.spec["head"]
        forward, upward = self.head_frame()
        depth = h["depth"]

        def aim(vector):
            ahead, rise, out = vector
            return _unit(forward * ahead + upward * rise + X * sign * out)

        base = self.head_point(config["base"][0], config["base"][1], sign * config["base"][2] * h["width"])
        length, radius = config["length"] * depth, config["radius"] * depth
        start, finish = aim(config["aim"]), aim(config["tip_aim"])
        middle = base + start * length * 0.55
        tip = middle + finish * length * 0.48
        path = bezier([base - start * radius * 0.8, middle, tip], 7)
        worn = self.spec["worn"]
        taper = (1.10, 1.0, 0.84, 0.66, 0.47, 0.28, 0.07 + 0.09 * worn)
        radii = [radius * share for share in taper]
        steps = len(path) - 1
        for index in range(steps):
            cover = "boss" if index == 0 else "horn"
            self.add(cone(path[index], path[index + 1], radii[index], radii[index + 1], bones, cover=cover,
                          k=(0.45 if index == 0 else 0.10) * radii[index], up=tuple(upward),
                          tags={"horn": (index / steps, (index + 1) / steps)}))
        if worn:
            # A healed chip near the tip of a fighting horn.
            self.add(blob(tip - finish * radius * 0.9 + upward * radius * 0.25, (radius * 0.22,) * 3, bones,
                          k=radius * 0.06, subtract=True))
        return tip

    def horns(self):
        config = self.spec["horns"]
        for sign in (1.0, -1.0):
            self._horn(config["brow"], sign)
        self._horn(config["nasal"], 1.0)

    def epijugals(self):
        """Short bony points at the cheek corners."""
        h = self.spec["head"]
        forward, upward = self.head_frame()
        for sign in (1.0, -1.0):
            base = self.head_point(0.36, -0.30, sign * h["width"] * 0.40)
            tip = base + _unit(-upward * 0.75 + X * sign * 0.62 - forward * 0.15) * h["depth"] * 0.22
            self.add(cone(base, tip, h["depth"] * 0.09, h["depth"] * 0.02, ("head",), cover="boss",
                          k=h["depth"] * 0.05))

    def frill(self):
        config = self.spec["frill"]
        h = self.spec["head"]
        forward, upward = self.head_frame()
        tilt = radians(config["tilt"])
        axis = _unit(-forward * cos(tilt) + upward * sin(tilt))
        normal = _unit(np.cross(X, axis))
        if float(np.dot(normal, upward)) < 0.0:
            normal = -normal
        length = config["length"] * h["length"]
        half = config["half_width"] * h["length"]
        thick = config["thickness"] * h["depth"]
        root = self.head_point(0.08, 0.30)
        center = root + axis * length * 0.40
        reach = length * 0.62
        self.add(blob(center, (half, reach, thick * 0.5), ("head",), axis=axis, up=tuple(normal), cover="frill",
                      k=thick * 0.8))
        if config["cup"]:
            # A shallow dish on the front face, raising the margin into a lip.
            hollow = center + normal * (config["cup"] * h["length"] + thick * 0.30) + axis * length * 0.06
            self.add(blob(hollow, (half * 0.80, reach * 0.74, config["cup"] * h["length"]), ("head",), axis=axis,
                          up=tuple(normal), k=thick * 0.5, subtract=True))
        margin = []
        for theta in np.radians(np.linspace(-112.0, 112.0, 25)):
            margin.append(center + X * half * sin(theta) * 0.97 + axis * reach * cos(theta) * 0.97)
        self.tube(margin, [thick * 0.52] * len(margin), ("head",), "frill", blend=0.4, up=normal,
                  tags={"rim": True})
        size = config["epoccipital_size"] * h["length"]
        for theta in np.radians(np.linspace(-96.0, 96.0, config["epoccipitals"])):
            at = center + X * half * sin(theta) + axis * reach * cos(theta)
            outward = _unit(X * sin(theta) / half + axis * cos(theta) / reach)
            self.add(cone(at - outward * size * 0.35, at + outward * size, size * 0.62, size * 0.10, ("head",),
                          aspect=(0.55, 1.0), up=tuple(normal), cover="boss", k=size * 0.25, tags={"rim": True}))
        for sign in (1.0, -1.0):
            # Squamosal bars: the frill's lower corners run down into the cheeks.
            low = center + X * sign * half * sin(radians(108.0)) + axis * reach * cos(radians(108.0))
            self.add(cone(low, self.head_point(0.30, -0.08, sign * h["width"] * 0.36), thick * 0.70, thick * 0.85,
                          ("head",), cover="frill", k=thick * 0.6))
