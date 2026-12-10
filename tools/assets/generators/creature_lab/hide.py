"""Creature Lab hide layers: fur, rosette armor, broken markings and bare-skin accents.

The production hide graph (`generators.paleo.shading.skin_material`) calls
`Hide.layer` at a few named points when a spec carries a `hide`; production
specs carry none, so their graphs are untouched. Per-vertex masks come from
mass tags (`paint`), painted beside the production cover weights. Everything
is object space in meters; this module imports Blender code lazily so the lab
specs stay importable by the pure-Python driver and tests.
"""

# `lab_paint` RGBA and `lab_paint2` RGBA, one mask per mass tag.
PAINT = ("flow", "ivory", "display", "bare")
PAINT2 = ("membrane", "horn_sheath", "ear", "carapace")
PATTERNS = ("plain", "soft_dapple", "broken_bands", "brindle", "saddle", "speckle")


def paint(mesh, prims, sharpness):
    """Write the lab masks; `flow` is how vertical the nearest masses run (limb fur hangs down)."""
    import numpy as np

    from generators.sculpt import sdf

    count = len(mesh.vertices)
    points = np.empty(count * 3)
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    unions = [prim for prim in prims if not prim.subtract]
    distances = [sdf.distance(prim, points).astype(np.float32) for prim in unions]
    nearest = np.min(distances, axis=0)
    first, second, total = np.zeros((count, 4)), np.zeros((count, 4)), np.zeros(count)
    for prim, distance in zip(unions, distances):
        weight = np.exp(-(distance - nearest) / sharpness)
        total += weight
        axis = np.asarray(prim.b, float) - np.asarray(prim.a, float) if prim.kind == "cone" else np.asarray(prim.axis)
        first[:, 0] += weight * abs(float(axis[2])) / max(float(np.linalg.norm(axis)), 1e-9)
        for slot, name in enumerate(PAINT[1:], start=1):
            if prim.tags.get(name):
                first[:, slot] += weight
        for slot, name in enumerate(PAINT2):
            if prim.tags.get(name):
                second[:, slot] += weight
    for name, values in (("lab_paint", first), ("lab_paint2", second)):
        layer = mesh.color_attributes.new(name, "FLOAT_COLOR", "POINT")
        layer.data.foreach_set("color", (values / total[:, None]).astype(np.float32).ravel())


def _srgb(red, green, blue):
    from generators.sculpt.bake import linear

    return (linear(red), linear(green), linear(blue), 1.0)


class Hide:
    """One species' lab hide: coat, armor style, marking style and accent colors."""

    def __init__(self, coat=None, armor=None, strand_mm=7.0, fur_contrast=1.0, crest=None, membrane=None,
                 ivory=(0.93, 0.89, 0.76), sheath=(0.24, 0.20, 0.15), rosette_mm=46.0, shell_tint=None,
                 rump_only=False, recessed_teeth=False):
        self.coat = coat
        self.armor = armor
        self.strand_mm = strand_mm
        self.fur_contrast = fur_contrast
        self.crest = crest
        self.membrane = membrane
        self.ivory = ivory
        self.sheath = sheath
        self.rosette_mm = rosette_mm
        self.shell_tint = shell_tint
        self.rump_only = rump_only
        self.recessed_teeth = recessed_teeth

    # -- dispatch -------------------------------------------------------------------
    def layer(self, name, n, ctx, value):
        handler = getattr(self, f"_{name}", None)
        return value if handler is None else handler(n, ctx, value)

    def _masks(self, n, ctx):
        if "lab" not in ctx:
            from generators.paleo.shading import _attribute

            ctx["lab"] = dict(zip(PAINT + PAINT2, _attribute(n, "lab_paint") + _attribute(n, "lab_paint2")))
        return ctx["lab"]

    # -- helpers ----------------------------------------------------------------------
    @staticmethod
    def _stretched(n, coords, per_meter, stretch, vertical, offset=0.0):
        """Coordinates scaled so noise cells run `stretch` times longer along the body (Y) or the limb (Z)."""
        vector = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
        n.link(coords, vector.inputs[0])
        along = per_meter / stretch
        vector.inputs[1].default_value = (per_meter, per_meter, along) if vertical else (per_meter, along, per_meter)
        vector.inputs[2].default_value = (offset, offset * 0.61, offset * 0.37)
        return vector.outputs[0]

    def _strands(self, n, ctx, width_mm, stretch, detail):
        """Fur streaks that lie back along the trunk and hang down the limbs."""
        from generators.paleo.shading import _noise

        masks = self._masks(n, ctx)
        per_meter = 1000.0 / width_mm
        body = _noise(n, self._stretched(n, ctx["coords"], per_meter, stretch, False, ctx["shift"]), 1.0, detail)
        limb = _noise(n, self._stretched(n, ctx["coords"], per_meter, stretch, True, ctx["shift"]), 1.0, detail)
        blend = n.ramp(masks["flow"], 0.38, 0.66)
        return n.math("ADD", n.math("MULTIPLY", body.outputs["Fac"], n.math("SUBTRACT", 1.0, blend)),
                      n.math("MULTIPLY", limb.outputs["Fac"], blend))

    def _fur(self, n, ctx):
        if "fur" not in ctx:
            fine = self._strands(n, ctx, self.strand_mm, 13.0, 3.0)
            clump = self._strands(n, ctx, self.strand_mm * 4.2, 5.0, 2.0)
            ctx["fur"] = (fine, clump)
        return ctx["fur"]

    # -- markings -------------------------------------------------------------------------
    def _pattern(self, n, ctx, value):
        from generators.paleo import shading

        style = ctx["spec"]["pattern"]
        if style not in PATTERNS:
            return value
        unit = ctx["unit"]
        warp = shading._noise(n, unit, 3.0, 3.0)
        bent = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
        n.link(warp.outputs["Color"], bent.inputs[0])
        bent.inputs[1].default_value = (0.11, 0.11, 0.11)
        n.link(unit, bent.inputs[2])
        vector = bent.outputs[0]
        x, y, z = ctx["xyz"]
        if style == "plain":
            cloud = shading._noise(n, vector, 5.0, 4.0)
            return n.math("MULTIPLY", n.ramp(cloud.outputs["Fac"], 0.50, 0.72), 0.30)
        if style == "soft_dapple":
            # Irregular blotches of two sizes, thinned out by a slow cloud so they never tile like polka dots.
            large = shading._voronoi(n, vector, 13.0, "SMOOTH_F1", 1.0)
            small = shading._voronoi(n, vector, 31.0, "SMOOTH_F1", 1.0)
            cloud = shading._noise(n, vector, 4.0, 3.0)
            spots = n.math("MAXIMUM", n.ramp(large.outputs["Distance"], 0.30, 0.14),
                           n.math("MULTIPLY", n.ramp(small.outputs["Distance"], 0.26, 0.12), 0.7))
            return n.math("MULTIPLY", n.math("MULTIPLY", spots, n.ramp(cloud.outputs["Fac"], 0.36, 0.62)), 0.62)
        if style == "broken_bands":
            # Bands of uneven width that fork, fade and break instead of marching like a barcode.
            wave = shading._wave(n, vector, 7.0, 9.0, "Y", 4.0)
            breakup = shading._noise(n, vector, 11.0, 4.0)
            width = shading._noise(n, unit, 2.2, 2.0)
            low = n.math("MULTIPLY_ADD", width.outputs["Fac"], 0.22, 0.44)
            band = n.ramp(n.math("SUBTRACT", wave, low), 0.0, 0.16)
            return n.math("MULTIPLY", band, n.ramp(breakup.outputs["Fac"], 0.34, 0.58))
        if style == "brindle":
            # Thin torn stripes; `rump_only` keeps them to the back half, as in striped marsupial predators.
            wave = shading._wave(n, vector, 15.0, 7.0, "Y", 3.0)
            breakup = shading._noise(n, vector, 8.0, 3.0)
            stripes = n.math("MULTIPLY", n.ramp(wave, 0.62, 0.84), n.ramp(breakup.outputs["Fac"], 0.36, 0.56))
            if not self.rump_only:
                return stripes
            snout, length = ctx["landmarks"]["snout"][1], ctx["length"]
            return n.math("MULTIPLY", stripes, n.ramp(y, snout + length * 0.36, snout + length * 0.56))
        if style == "saddle":
            # A darker cape over the back that frays into the flank, plus faint clouding.
            fray = shading._noise(n, vector, 7.0, 4.0)
            cape = n.ramp(n.math("ADD", ctx["normal"][2], n.math("MULTIPLY_ADD", fray.outputs["Fac"], 0.7, -0.35)),
                          0.30, 0.75)
            return n.math("MULTIPLY", cape, 0.75)
        # speckle: dense small flecks over a clouded ground.
        fleck = shading._voronoi(n, vector, 60.0, "F1", 1.0)
        cloud = shading._noise(n, vector, 6.0, 4.0)
        return n.math("MAXIMUM", n.math("MULTIPLY", n.ramp(fleck.outputs["Distance"], 0.22, 0.10), 0.8),
                      n.math("MULTIPLY", n.ramp(cloud.outputs["Fac"], 0.52, 0.70), 0.6))

    # -- coat ---------------------------------------------------------------------------------
    def _creases(self, n, ctx):
        if "creases" not in ctx:
            ctx["creases"] = self._strands(n, ctx, self.strand_mm * 3.0, 2.2, 4.0)
        return ctx["creases"]

    def _skin(self, n, ctx, value):
        if self.coat not in ("fur", "leather"):
            return value
        from generators.sculpt.bake import color as _color

        appearance = ctx["appearance"]
        if self.coat == "leather":
            # Bare wrinkled hide: dark creases and pale worn ridges over the marked ground, no scale cells.
            creases = self._creases(n, ctx)
            coat = n.mix(n.math("MULTIPLY", n.ramp(creases, 0.56, 0.40), 0.42 * self.fur_contrast), ctx["base"],
                         _color(appearance, "pattern"))
            return n.mix(n.math("MULTIPLY", n.ramp(creases, 0.60, 0.80), 0.16 * self.fur_contrast), coat,
                         _color(appearance, "belly"))
        fine, clump = self._fur(n, ctx)
        coat = ctx["base"]  # countershaded and marked, before the production scale cells
        k = self.fur_contrast
        coat = n.mix(n.math("MULTIPLY", n.ramp(clump, 0.62, 0.36), 0.34 * k), coat, _color(appearance, "pattern"))
        coat = n.mix(n.math("MULTIPLY", n.ramp(fine, 0.40, 0.20), 0.30 * k), coat, _color(appearance, "pattern"))
        coat = n.mix(n.math("MULTIPLY", n.ramp(fine, 0.58, 0.82), 0.26 * k), coat, _color(appearance, "belly"))
        return coat

    def _skin_height(self, n, ctx, value):
        if self.coat == "leather":
            return n.math("MULTIPLY", self._creases(n, ctx), 2.4)
        if self.coat != "fur":
            return value
        fine, clump = self._fur(n, ctx)
        return n.math("ADD", n.math("MULTIPLY", fine, 1.6), n.math("MULTIPLY", clump, 2.2))

    # -- armor ----------------------------------------------------------------------------------
    def _rosettes(self, n, ctx):
        if "rosettes" not in ctx:
            from generators.paleo.shading import _scaled, _voronoi

            vector = _scaled(n, ctx["coords"], 1.0, (ctx["shift"], ctx["shift"] * 0.6, ctx["shift"] * 0.3))
            per_meter = 1000.0 / self.rosette_mm
            edge = _voronoi(n, vector, per_meter, "DISTANCE_TO_EDGE", 0.75)
            cell = _voronoi(n, vector, per_meter, "F1", 0.75)
            ctx["rosettes"] = (edge.outputs["Distance"], cell.outputs["Distance"], cell.outputs["Color"])
        return ctx["rosettes"]

    def _shell(self, n, ctx, value):
        if self.armor != "rosette":
            return value
        from generators.sculpt.bake import color as _color

        appearance = ctx["appearance"]
        edge, center, tint = self._rosettes(n, ctx)
        ground = n.mix(n.ramp(ctx["normal"][2], -0.1, 0.8), _color(appearance, "flank"), _color(appearance, "dorsal"))
        if self.shell_tint:
            ground = n.mix(0.55, ground, _srgb(*self.shell_tint))
        # Each osteoderm: a raised central figure, a sulcus around it and a dark seam to its neighbors.
        tone = n.new("ShaderNodeSeparateColor")
        n.link(tint, tone.inputs["Color"])
        plate = n.mix(n.math("MULTIPLY", tone.outputs[0], 0.30), ground, _color(appearance, "belly"))
        plate = n.mix(n.math("MULTIPLY", n.ramp(center, 0.34, 0.24), 0.26), plate, _color(appearance, "belly"))
        sulcus = n.math("MULTIPLY", n.ramp(center, 0.30, 0.38), n.ramp(center, 0.50, 0.42))
        plate = n.mix(n.math("MULTIPLY", sulcus, 0.42), plate, _color(appearance, "pattern"))
        return n.mix(n.math("MULTIPLY", n.ramp(edge, 0.10, 0.0), 0.85), plate, (0.02, 0.018, 0.015, 1.0))

    def _shell_height(self, n, ctx, value):
        if self.armor != "rosette":
            return value
        edge, center, _ = self._rosettes(n, ctx)
        boss = n.ramp(center, 0.40, 0.10)
        return n.math("ADD", n.math("MULTIPLY", n.ramp(edge, 0.0, 0.14), 1.8), n.math("MULTIPLY", boss, 1.4))

    def _height(self, n, ctx, value):
        """Bake the sail's fine grain or the rosette profile of scute-tagged armor."""
        if self.crest:
            from generators.paleo.shading import _noise

            display = n.ramp(self._masks(n, ctx)["display"], 0.28, 0.70)
            stretched = self._stretched(n, ctx["coords"], 120.0, 6.0, True, ctx["shift"])
            grain = _noise(n, stretched, 1.0, 2).outputs["Fac"]
            return n.mix(display, value, n.math("MULTIPLY", grain, 0.24))
        if self.armor != "rosette":
            return value
        masks = self._masks(n, ctx)
        edge, center, _ = self._rosettes(n, ctx)
        relief = n.math("ADD", n.math("MULTIPLY", n.ramp(edge, 0.0, 0.14), 1.8),
                        n.math("MULTIPLY", n.ramp(center, 0.40, 0.10), 1.4))
        return n.mix(n.math("MULTIPLY", masks["carapace"], ctx["cover"][3]), value, relief)

    # -- accents painted over every cover -----------------------------------------------------------
    def _overlay(self, n, ctx, value):
        from generators.paleo import shading
        from generators.sculpt.bake import color as _color

        masks = self._masks(n, ctx)
        appearance = ctx["appearance"]
        x, y, z = ctx["xyz"]
        color = value
        if self.armor == "rosette":
            # Head shield, tail rings and club carry the same osteoderm mosaic as the dome.
            scute = ctx["cover"][3]
            armor = n.math("MULTIPLY", masks["carapace"], scute)
            color = n.mix(armor, color, self._shell(n, ctx, color))
        if self.membrane:
            wrinkle = shading._noise(n, self._stretched(n, ctx["coords"], 90.0, 9.0, True, ctx["shift"]), 1.0, 3.0)
            skin = n.mix(n.ramp(wrinkle.outputs["Fac"], 0.35, 0.70), _srgb(*self.membrane),
                         _srgb(*(c * 0.62 for c in self.membrane)))
            color = n.mix(n.ramp(masks["membrane"], 0.25, 0.65), color, skin)
        if self.crest:
            # Display sail: pale ground, accent flush along the front spar, dark fraying rays toward the rim.
            ground, flush, ray = (_srgb(*c) for c in self.crest)
            base_z = ctx["landmarks"]["skull_base"][2]
            height = ctx["landmarks"]["head_depth"]
            rays = shading._wave(n, ctx["unit"], 46.0, 5.0, "Y", 2.0)
            sail = n.mix(n.math("MULTIPLY", n.ramp(rays, 0.55, 0.85), n.ramp(z, base_z + height * 1.2,
                                                                         base_z + height * 3.2)), ground, ray)
            # The flush fades back from the front spar, frayed by a slow cloud so it never ends on a ruled line.
            cloud = shading._noise(n, ctx["unit"], 6.0, 3.0)
            reach = n.math("MULTIPLY_ADD", cloud.outputs["Fac"], height * 2.4, -height * 1.2)
            front = n.ramp(n.math("ADD", y, reach), ctx["landmarks"]["skull_base"][1] + height * 1.2,
                           ctx["landmarks"]["skull_base"][1] - height * 2.4)
            sail = n.mix(n.math("MULTIPLY", front, 0.9), sail, flush)
            color = n.mix(n.ramp(masks["display"], 0.25, 0.60), color, sail)
        sheath = n.ramp(masks["horn_sheath"], 0.30, 0.70)
        streak = shading._noise(n, self._stretched(n, ctx["coords"], 160.0, 10.0, True, ctx["shift"]), 1.0, 2.0)
        horn = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.70), _srgb(*self.sheath),
                     _srgb(*(min(1.0, c * 1.9 + 0.08) for c in self.sheath)))
        color = n.mix(sheath, color, horn)
        ivory = n.ramp(masks["ivory"], 0.45, 0.72)
        stain = shading._noise(n, self._stretched(n, ctx["coords"], 120.0, 8.0, True, ctx["shift"]), 1.0, 2.0)
        tooth = n.mix(n.math("MULTIPLY", n.ramp(stain.outputs["Fac"], 0.45, 0.75), 0.35), _srgb(*self.ivory),
                      _srgb(self.ivory[0] * 0.86, self.ivory[1] * 0.76, self.ivory[2] * 0.56))
        color = n.mix(ivory, color, tooth)
        bare = n.ramp(masks["bare"], 0.30, 0.65)
        color = n.mix(bare, color, (0.030, 0.024, 0.022, 1.0))
        ear = n.math("MULTIPLY", n.ramp(masks["ear"], 0.45, 0.80), 0.30)
        return n.mix(ear, color, _color(appearance, "pattern"))

    def _mouth(self, n, ctx, value):
        """Blend separate tooth accents into the inward turn of the mouth seam."""
        if not self.recessed_teeth:
            return value
        gums, teeth = value
        _, y, _ = ctx["xyz"]
        nx, _, _ = ctx["normal"]
        inward = n.ramp(n.math("ABSOLUTE", nx), 0.85, 0.55)
        depth = ctx["landmarks"]["head_depth"]
        corner, snout = ctx["landmarks"]["mouth_corner_y"], ctx["landmarks"]["snout"][1]
        along = n.ramp(y, snout + depth * 0.1, corner)
        segments = n.ramp(n.math("SINE", n.math("MULTIPLY", along, 60.0)), -0.30, 0.46)
        teeth = n.math("MULTIPLY", teeth, n.math("MULTIPLY", inward, segments))
        return n.math("MULTIPLY", gums, 0.56), teeth

    def _roughness(self, n, ctx, value):
        masks = self._masks(n, ctx)
        rough = value
        if self.crest:
            display = n.ramp(masks["display"], 0.28, 0.70)
            rough = n.math("MULTIPLY_ADD", display, -0.13, rough, clamp=True)
        if self.coat == "fur":
            keratin, claw = ctx["cover"][1], ctx["detail"][2]
            hairy = n.math("MULTIPLY", n.math("SUBTRACT", 1.0, ctx["eyes"]["eye"]),
                           n.math("SUBTRACT", 1.0, n.math("MAXIMUM", keratin, claw)))
            hairy = n.math("MULTIPLY", hairy, n.math("SUBTRACT", 1.0, n.ramp(masks["ivory"], 0.45, 0.72)))
            if self.crest:
                hairy = n.math("MULTIPLY", hairy, n.math("SUBTRACT", 1.0, display))
            rough = n.math("MULTIPLY_ADD", hairy, 0.21, rough, clamp=True)
        rough = n.math("MULTIPLY_ADD", n.ramp(masks["ivory"], 0.45, 0.72), -0.26, rough, clamp=True)
        rough = n.math("MULTIPLY_ADD", n.ramp(masks["bare"], 0.30, 0.65), -0.22, rough, clamp=True)
        return rough
