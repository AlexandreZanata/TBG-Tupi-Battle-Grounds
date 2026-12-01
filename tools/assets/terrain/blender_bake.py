"""Blender entry: bake one terrain proposal's four seamless layers to raw fields.

Run headless by tools/assets/terrain/build.py:
    blender --background --factory-startup --python blender_bake.py -- RECIPE OUT.npz

Every procedural input is evaluated on a flat 4D torus,
(Ru cos 2πu, Ru sin 2πu, Rv cos 2πv, Rv sin 2πv), so each layer repeats
exactly on both image axes. Each layer bakes twice through an emission
shader: linear albedo, then (height, roughness, unused). Post-processing
happens on the host (maps.py).
"""

import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np

TAU = 2.0 * math.pi
LAYERS = ("grass", "forest_soil", "dirt_path", "wet_soil")
SAMPLES = 4


def hex_linear(code):
    code = code.lstrip("#")
    values = []
    for index in (0, 2, 4):
        c = int(code[index:index + 2], 16) / 255.0
        values.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*values, 1.0)


class Graph:
    """Readable shader graph construction with seeded, independent noises."""

    def __init__(self, material, seed):
        self.nodes = material.node_tree.nodes
        self.links = material.node_tree.links
        self.nodes.clear()
        self.counter = 0
        self.seed = seed
        coordinates = self.nodes.new("ShaderNodeTexCoord")
        split = self.nodes.new("ShaderNodeSeparateXYZ")
        self.links.new(coordinates.outputs["UV"], split.inputs[0])
        self.u, self.v = split.outputs[0], split.outputs[1]

    def _input(self, socket, value):
        if isinstance(value, (int, float)):
            socket.default_value = value
        elif isinstance(value, tuple):
            socket.default_value = value
        else:
            self.links.new(value, socket)

    def math(self, operation, a, b=0.0, clamp=False):
        node = self.nodes.new("ShaderNodeMath")
        node.operation = operation
        node.use_clamp = clamp
        self._input(node.inputs[0], a)
        self._input(node.inputs[1], b)
        return node.outputs[0]

    def add(self, a, b):
        return self.math("ADD", a, b)

    def mul(self, a, b):
        return self.math("MULTIPLY", a, b)

    def sub(self, a, b):
        return self.math("SUBTRACT", a, b)

    def clamp(self, a):
        return self.math("ADD", a, 0.0, clamp=True)

    def smooth(self, value, low, high):
        """0 below `low`, 1 above `high` (reversed when low > high)."""
        node = self.nodes.new("ShaderNodeMapRange")
        node.interpolation_type = "SMOOTHSTEP"
        node.clamp = True
        self._input(node.inputs["Value"], value)
        node.inputs["From Min"].default_value = low
        node.inputs["From Max"].default_value = high
        return node.outputs[0]

    def mix(self, factor, a, b):
        node = self.nodes.new("ShaderNodeMix")
        node.data_type = "RGBA"
        node.clamp_factor = True
        self._input(node.inputs[0], factor)
        self._input(node.inputs[6], a)
        self._input(node.inputs[7], b)
        return node.outputs[2]

    def channel(self, color, index):
        node = self.nodes.new("ShaderNodeSeparateColor")
        self._input(node.inputs[0], color)
        return node.outputs[index]

    def offset(self):
        """A seeded 4D offset that makes each noise call independent."""
        self.counter += 1
        state = (self.seed * 1_000_003 + self.counter * 7919) % 2_147_483_647
        values = []
        for _ in range(4):
            state = (state * 48271) % 2_147_483_647
            values.append((state / 2_147_483_647) * 200.0 - 100.0)
        return values

    def torus(self, u=None, v=None, stretch_u=1.0, stretch_v=1.0):
        """4D point on a flat torus; `stretch_*` < 1 elongates features along that axis."""
        u = self.u if u is None else u
        v = self.v if v is None else v
        ru, rv = stretch_u / TAU, stretch_v / TAU
        au, av = self.mul(u, TAU), self.mul(v, TAU)
        ox, oy, oz, ow = self.offset()
        x = self.add(self.mul(self.math("COSINE", au), ru), ox)
        y = self.add(self.mul(self.math("SINE", au), ru), oy)
        z = self.add(self.mul(self.math("COSINE", av), rv), oz)
        w = self.add(self.mul(self.math("SINE", av), rv), ow)
        combine = self.nodes.new("ShaderNodeCombineXYZ")
        for index, socket in enumerate((x, y, z)):
            self.links.new(socket, combine.inputs[index])
        return combine.outputs[0], w

    def noise(self, scale, detail=4.0, roughness=0.55, distortion=0.0, kind="FBM", point=None,
              lacunarity=2.0):
        vector, w = point or self.torus()
        node = self.nodes.new("ShaderNodeTexNoise")
        node.noise_dimensions = "4D"
        node.noise_type = kind
        node.normalize = True
        self.links.new(vector, node.inputs["Vector"])
        self.links.new(w, node.inputs["W"])
        node.inputs["Scale"].default_value = scale
        node.inputs["Detail"].default_value = detail
        node.inputs["Roughness"].default_value = roughness
        node.inputs["Lacunarity"].default_value = lacunarity
        node.inputs["Distortion"].default_value = distortion
        return node.outputs["Fac"]

    def voronoi(self, scale, point=None, randomness=1.0, feature="F1"):
        vector, w = point or self.torus()
        node = self.nodes.new("ShaderNodeTexVoronoi")
        node.voronoi_dimensions = "4D"
        node.feature = feature
        self.links.new(vector, node.inputs["Vector"])
        self.links.new(w, node.inputs["W"])
        node.inputs["Scale"].default_value = scale
        node.inputs["Randomness"].default_value = randomness
        distance = node.outputs["Distance"]
        color = node.outputs.get("Color")
        return distance, color

    def warped(self, amount, scale=5.0, stretch_u=1.0, stretch_v=1.0, skew=((1, 0), (0, 1))):
        """A torus point whose (u, v) are displaced by periodic noise, then
        sheared by an integer matrix. Integer coefficients keep the period,
        so stretched features can lie along diagonals as well as the axes."""
        du = self.mul(self.sub(self.noise(scale, detail=2.0), 0.5), amount)
        dv = self.mul(self.sub(self.noise(scale, detail=2.0), 0.5), amount)
        u, v = self.add(self.u, du), self.add(self.v, dv)
        (a, b), (c, d) = skew
        across = self.add(self.mul(u, a), self.mul(v, b))
        along = self.add(self.mul(u, c), self.mul(v, d))
        return self.torus(across, along, stretch_u, stretch_v)

    def output(self, color):
        emission = self.nodes.new("ShaderNodeEmission")
        self._input(emission.inputs["Color"], color)
        emission.inputs["Strength"].default_value = 1.0
        out = self.nodes.new("ShaderNodeOutputMaterial")
        self.links.new(emission.outputs[0], out.inputs["Surface"])
        return out

    def fields(self, height, roughness):
        combine = self.nodes.new("ShaderNodeCombineColor")
        self._input(combine.inputs[0], height)
        self._input(combine.inputs[1], roughness)
        combine.inputs[2].default_value = 0.0
        return combine.outputs[0]


def cells(g, scale, point, randomness=1.0):
    """A space-filling tessellation: distance to the cell edge and the cell's
    random color. On the 4D torus every texel belongs to some cell."""
    edge, _ = g.voronoi(scale, point, randomness, feature="DISTANCE_TO_EDGE")
    _, color = g.voronoi(scale, point, randomness, feature="F1")
    return edge, color


def blobs(g, scale, density, radius, point):
    """Round (or, on stretched points, elliptical) shapes in a random subset
    of cells: (mask, dome, cell color). 4D F1 distances on the torus span
    about 0.2-0.9, so `radius` near 0.45 fills a few cells per hundred."""
    distance, cell = g.voronoi(scale, point)
    chosen = g.math("LESS_THAN", g.channel(cell, 0), density)
    mask = g.mul(g.smooth(distance, radius, radius - 0.05), chosen)
    dome = g.mul(g.smooth(distance, radius, radius - 0.22), chosen)
    return mask, dome, cell


ORIENTATIONS = (((1, 0), (0, 1)), ((0, 1), (1, 0)), ((1, 1), (1, -1)), ((1, -1), (1, 1)),
                ((2, 1), (-1, 2)), ((1, 2), (2, -1)))


def blades(g, scale, warp, stretch=0.3):
    """Short blade strokes in six directions; soft low-frequency masks let
    each clump lean one way. Ridged noise peaks reach about 0.36."""
    total = 0.0
    for skew in ORIENTATIONS:
        ridge = g.noise(scale, 2.0, 0.5, kind="RIDGED_MULTIFRACTAL",
                        point=g.warped(warp, 4.0, 1.0, stretch, skew))
        region = g.smooth(g.noise(3.5, 2.0, 0.5), 0.42, 0.62)
        stroke = g.mul(g.smooth(ridge, 0.12, 0.30), region)
        total = stroke if total == 0.0 else g.math("MAXIMUM", total, stroke)
    return total


def grass(g, p):
    c = {key: hex_linear(value) for key, value in p["colors"].items()}
    tone = g.noise(6.0, 4.0, 0.55)
    clumps = g.noise(p["clump_scale"], 4.0, 0.6, distortion=0.4)
    mound = g.smooth(clumps, 0.35, 0.7)
    lines = blades(g, p["blade_scale"], 0.05)
    fine = g.smooth(g.noise(p["blade_scale"] * 3.0, 2.0, 0.6), 0.5, 0.8)
    shadow = g.smooth(g.noise(p["blade_scale"] * 1.6, 2.0, 0.6), 0.45, 0.22)
    dry = g.smooth(g.add(tone, g.mul(g.sub(g.noise(18.0, 3.0, 0.5), 0.5), 0.5)),
                   1.0 - p["dry_amount"], 1.12 - p["dry_amount"])
    patch = g.noise(5.0, 5.0, 0.6, distortion=0.6)
    bare = g.mul(g.smooth(patch, 1.0 - p["soil_amount"], 1.05 - p["soil_amount"] * 0.5),
                 g.sub(1.0, g.mul(lines, 0.8)))
    color = g.mix(g.add(g.mul(tone, 0.4), g.mul(mound, 0.6)), c["deep"], c["mid"])
    color = g.mix(g.mul(shadow, 0.5), color, c["deep"])
    color = g.mix(g.add(g.mul(lines, 0.6), g.mul(fine, 0.25)), color, c["light"])
    color = g.mix(g.mul(dry, g.add(0.3, g.mul(lines, 0.5))), color, c["dry"])
    color = g.mix(g.mul(bare, 0.8), color, c["soil"])
    height = g.clamp(g.sub(g.add(0.15, g.add(g.mul(mound, 0.3), g.add(g.mul(lines, 0.45), g.mul(fine, 0.15)))),
                           g.add(g.mul(shadow, 0.15), g.mul(bare, 0.35))))
    lo, hi = p["roughness"]
    roughness = g.add(lo, g.mul(g.clamp(g.add(0.6, g.sub(g.mul(dry, 0.4), g.mul(lines, 0.3)))), hi - lo))
    return color, height, roughness


def forest_soil(g, p):
    c = {key: hex_linear(value) for key, value in p["colors"].items()}
    grain = g.noise(240.0, 2.0, 0.6)
    crumbs = g.noise(70.0, 3.0, 0.6)
    patches = g.noise(9.0, 4.0, 0.55)
    color = g.mix(g.add(g.mul(grain, 0.3), g.add(g.mul(crumbs, 0.35), g.mul(patches, 0.35))), c["dark"], c["mid"])
    height = g.add(0.2, g.add(g.mul(crumbs, 0.2), g.mul(grain, 0.1)))
    covered = 0.0
    layers = ((p["leaf_scale"], ORIENTATIONS[0]), (p["leaf_scale"] * 1.2, ORIENTATIONS[2]),
              (p["leaf_scale"] * 1.45, ORIENTATIONS[3]), (p["leaf_scale"] * 1.75, ORIENTATIONS[1]))
    for index, (scale, skew) in enumerate(layers):
        mask, dome, cell = blobs(g, scale, p["leaf_density"], 0.53, g.warped(0.06, 5.0, 1.0, 0.5, skew))
        tone = g.mix(g.smooth(g.channel(cell, 1), 0.32, 0.36), c["leaf_c"], c["leaf_a"])
        tone = g.mix(g.smooth(g.channel(cell, 1), 0.70, 0.74), tone, c["leaf_b"])
        rim = g.smooth(dome, 0.35, 0.0)
        tone = g.mix(g.add(g.mul(rim, 0.35), g.mul(g.channel(cell, 2), 0.2)), tone, c["dark"])
        color = g.mix(mask, color, tone)
        height = g.mix(mask, height, g.add(0.45 + index * 0.05, g.mul(dome, 0.2)))
        covered = mask if covered == 0.0 else g.math("MAXIMUM", covered, mask)
    ridge = g.noise(7.0, 3.0, 0.5, kind="RIDGED_MULTIFRACTAL", point=g.warped(0.10, 4.0, 1.0, 0.3))
    twig = g.mul(g.smooth(ridge, 0.18, 0.32),
                 g.smooth(g.noise(4.0, 2.0, 0.5), 1.0 - p["twig_density"] * 2.2, 1.0 - p["twig_density"]))
    color = g.mix(twig, color, c["twig"])
    height = g.clamp(g.add(height, g.mul(twig, 0.4)))
    lo, hi = p["roughness"]
    roughness = g.add(lo, g.mul(g.sub(1.0, g.mul(covered, 0.3)), hi - lo))
    return color, height, roughness


def dirt_path(g, p):
    c = {key: hex_linear(value) for key, value in p["colors"].items()}
    mottle = g.noise(14.0, 5.0, 0.6)
    grain = g.noise(200.0, 2.0, 0.6)
    sand = g.noise(90.0, 3.0, 0.6)
    color = g.mix(g.add(g.mul(mottle, 0.5), g.add(g.mul(grain, 0.25), g.mul(sand, 0.25))), c["damp"], c["earth"])
    color = g.mix(g.mul(g.smooth(mottle, 0.55, 0.75), 0.45), color, c["light"])
    crack_edge, _ = g.voronoi(7.0, g.warped(0.10, 5.0), feature="DISTANCE_TO_EDGE")
    cracks = g.mul(g.smooth(crack_edge, 0.02, 0.0), g.smooth(g.noise(5.0, 2.0, 0.5), 0.5, 0.62))
    color = g.mix(g.mul(cracks, 0.45), color, c["damp"])
    damp = g.smooth(g.noise(8.0, 3.0, 0.5), 0.6, 0.74)
    color = g.mix(g.mul(damp, 0.4), color, c["damp"])
    lumps = g.noise(24.0, 4.0, 0.6)
    color = g.mix(g.mul(g.smooth(lumps, 0.6, 0.4), 0.25), color, c["damp"])
    height = g.add(0.2, g.sub(g.add(g.mul(mottle, 0.12), g.add(g.mul(sand, 0.08), g.mul(lumps, 0.2))),
                              g.mul(cracks, 0.12)))
    covered = 0.0
    for scale, density, radius, lift in ((p["pebble_scale"], p["pebble_density"], 0.47, 0.28),
                                         (p["gravel_scale"], p["gravel_density"], 0.46, 0.16)):
        mask, dome, cell = blobs(g, scale, density, radius, g.warped(0.03, 7.0))
        speck = g.noise(scale * 5.0, 2.0, 0.5)
        tone = g.mix(g.channel(cell, 1), c["pebble_a"], c["pebble_b"])
        # Stones sit in the soil: tinted by it and darker toward their buried rims.
        tone = g.mix(g.add(0.5, g.mul(g.channel(cell, 2), 0.3)), tone, c["earth"])
        tone = g.mix(g.add(g.mul(speck, 0.2), g.mul(g.smooth(dome, 0.5, 0.0), 0.35)), tone, c["damp"])
        color = g.mix(mask, color, tone)
        height = g.math("MAXIMUM", height, g.mul(g.add(0.3, g.mul(dome, lift)), mask))
        covered = mask if covered == 0.0 else g.math("MAXIMUM", covered, mask)
    lo, hi = p["roughness"]
    roughness = g.add(lo, g.mul(g.clamp(g.sub(g.add(0.8, g.mul(grain, 0.2)),
                                              g.add(g.mul(damp, 0.4), g.mul(covered, 0.3)))), hi - lo))
    return color, g.clamp(height), roughness


def wet_soil(g, p):
    c = {key: hex_linear(value) for key, value in p["colors"].items()}
    broad = g.noise(12.0, 5.0, 0.6)
    grain = g.noise(180.0, 2.0, 0.6)
    clods = g.noise(40.0, 4.0, 0.6)
    color = g.mix(g.smooth(g.add(g.mul(broad, 0.5), g.add(g.mul(grain, 0.2), g.mul(clods, 0.3))), 0.3, 0.7),
                  c["dark"], c["mud"])
    ripples = g.noise(22.0, 3.0, 0.55, kind="RIDGED_MULTIFRACTAL",
                      point=g.warped(0.08, 4.0, 1.0, 0.35, ORIENTATIONS[4]))
    silt = g.smooth(ripples, 0.12, 0.32)
    color = g.mix(g.mul(silt, 0.45), color, c["silt"])
    puddle = g.smooth(g.noise(7.0, 3.0, 0.5), 1.0 - p["puddle_amount"], 1.06 - p["puddle_amount"] * 0.7)
    color = g.mix(g.mul(puddle, 0.5), color, c["dark"])
    bits, _, _ = blobs(g, 45.0, 0.3, 0.44, g.warped(0.05, 6.0, 1.0, 0.5, ORIENTATIONS[2]))
    color = g.mix(g.mul(bits, 0.2), color, c["silt"])
    mask, dome, stone_cell = blobs(g, 30.0, p["pebble_density"], 0.46, g.warped(0.03, 7.0))
    stone = g.mix(g.add(0.45, g.mul(g.channel(stone_cell, 1), 0.3)), c["pebble"], c["mud"])
    color = g.mix(g.mul(mask, 0.85), color, stone)
    height = g.add(0.05, g.add(g.mul(broad, 0.25), g.add(g.mul(grain, 0.08), g.add(g.mul(clods, 0.2),
                                                                                  g.mul(silt, 0.12)))))
    height = g.sub(height, g.mul(puddle, 0.22))
    height = g.math("MAXIMUM", height, g.mul(g.add(0.3, g.mul(dome, 0.35)), mask))
    lo, hi = p["roughness"]
    roughness = g.add(lo, g.mul(g.clamp(g.sub(g.add(0.65, g.mul(silt, 0.35)), g.mul(puddle, 0.8))), hi - lo))
    return color, g.clamp(height), roughness


BUILDERS = {"grass": grass, "forest_soil": forest_soil, "dirt_path": dirt_path, "wet_soil": wet_soil}


def scene_setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.seed = 0
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = False
    scene.render.bake.margin = 0
    bpy.ops.mesh.primitive_plane_add(size=1.0)
    plane = bpy.context.active_object
    material = bpy.data.materials.new("terrain_bake")
    material.use_nodes = True
    plane.data.materials.append(material)
    return plane, material


def bake_layer(material, layer, params, seed, size):
    arrays = {}
    for target in ("albedo", "fields"):
        g = Graph(material, seed)
        color, height, roughness = BUILDERS[layer](g, params)
        g.output(color if target == "albedo" else g.fields(height, roughness))
        image = bpy.data.images.new(f"{layer}_{target}", width=size, height=size, alpha=False,
                                    float_buffer=True)
        image.colorspace_settings.name = "Non-Color"
        node = material.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        material.node_tree.nodes.active = node
        bpy.ops.object.bake(type="EMIT", margin=0)
        data = np.empty(size * size * 4, dtype=np.float32)
        image.pixels.foreach_get(data)
        # Blender stores rows bottom-up; the host works top-down.
        arrays[f"{layer}_{target}"] = data.reshape(size, size, 4)[::-1, :, :3].copy()
        bpy.data.images.remove(image)
    return arrays


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    recipe = json.loads(Path(argv[0]).read_text(encoding="utf-8"))
    out = Path(argv[1])
    only = argv[2:] or LAYERS
    plane, material = scene_setup()
    bpy.context.view_layer.objects.active = plane
    plane.select_set(True)
    arrays = {}
    for index, layer in enumerate(LAYERS):
        if layer not in only:
            continue
        arrays.update(bake_layer(material, layer, recipe["layers"][layer], recipe["seed"] + index,
                                 recipe["size_px"]))
    np.savez(out, **arrays)


if __name__ == "__main__":
    main()
