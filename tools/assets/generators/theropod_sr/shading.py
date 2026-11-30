"""Procedural skin on the sculpt, baked to glTF textures on the runtime mesh (ART-009).

The sculpt material builds scales, folds, markings, eyes and mouth from
object-space nodes only. Cycles bakes it, with the sculpt's geometry, into
base color, tangent-space normal and an occlusion/roughness/metallic image.
Skin stays dielectric (metallic 0). Scales are never geometry.
"""

import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

COLOR_SIZE = 1024
NORMAL_SIZE = 1024
ORM_SIZE = 512
BAKE_MARGIN = 16
# Fraction of baked occlusion multiplied into the base color, so crevices
# read under the runtime's flat ambient light as well as in the ORM image.
COLOR_OCCLUSION = 0.45


class Nodes:
    """Small helper for readable node graphs."""

    def __init__(self, material):
        self.tree = material.node_tree
        self.nodes = self.tree.nodes
        self.links = self.tree.links

    def new(self, kind, **inputs):
        node = self.nodes.new(kind)
        for key, value in inputs.items():
            if key.startswith("_"):
                setattr(node, key[1:], value)
            else:
                node.inputs[key].default_value = value
        return node

    def link(self, output, target):
        self.links.new(output, target)
        return target

    def math(self, operation, *operands, clamp=False):
        node = self.nodes.new("ShaderNodeMath")
        node.operation = operation
        node.use_clamp = clamp
        for index, value in enumerate(operands):
            if isinstance(value, (int, float)):
                node.inputs[index].default_value = value
            else:
                self.links.new(value, node.inputs[index])
        return node.outputs[0]

    def mix(self, factor, a, b):
        node = self.nodes.new("ShaderNodeMix")
        node.data_type = "RGBA"
        for socket, value in ((node.inputs[0], factor), (node.inputs[6], a), (node.inputs[7], b)):
            if isinstance(value, (int, float)):
                socket.default_value = value
            elif isinstance(value, tuple):
                socket.default_value = value
            else:
                self.links.new(value, socket)
        return node.outputs[2]

    def ramp(self, value, low, high):
        node = self.nodes.new("ShaderNodeMapRange")
        node.inputs["From Min"].default_value = low
        node.inputs["From Max"].default_value = high
        node.interpolation_type = "SMOOTHSTEP"
        self.links.new(value, node.inputs["Value"])
        return node.outputs[0]


def _linear(value):
    return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4


def _color(appearance, key):
    """Recipes author display (sRGB) colors; shader inputs are linear."""
    return tuple(_linear(appearance[f"{key}_{channel}"]) for channel in ("r", "g", "b")) + (1.0,)


def skin_material(appearance, landmarks, seed):
    """The sculpt's procedural skin: one graph, steered by recipe numbers."""
    material = bpy.data.materials.new("Theropod SR sculpt skin")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    geometry = n.new("ShaderNodeNewGeometry")
    separate = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, separate.inputs[0])
    x, y, z = separate.outputs
    normal_xyz = n.new("ShaderNodeSeparateXYZ")
    n.link(geometry.outputs["Normal"], normal_xyz.inputs[0])
    nx, _, nz = normal_xyz.outputs
    offset = (seed % 997) * 0.013

    # Dorsal mask: up-facing skin plus a band along the spine.
    dorsal = n.ramp(nz, -0.15, 0.75)
    belly = n.ramp(nz, -0.25, -0.85)

    # Scales: Voronoi cells, larger on the back, finer on belly and face.
    scale_mm = appearance["scale_size_mm"]
    size = n.new("ShaderNodeMath", _operation="MULTIPLY_ADD")
    n.link(dorsal, size.inputs[0])
    size.inputs[1].default_value = 1000.0 / scale_mm * -0.35
    size.inputs[2].default_value = 1000.0 / scale_mm
    shifted = n.new("ShaderNodeVectorMath", _operation="ADD")
    n.link(coords, shifted.inputs[0])
    shifted.inputs[1].default_value = (offset, offset * 0.7, offset * 0.3)
    cells = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    cells.inputs["Randomness"].default_value = 0.85
    n.link(shifted.outputs[0], cells.inputs["Vector"])
    n.link(size.outputs[0], cells.inputs["Scale"])
    tint = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
    tint.inputs["Randomness"].default_value = 0.85
    n.link(shifted.outputs[0], tint.inputs["Vector"])
    n.link(size.outputs[0], tint.inputs["Scale"])
    groove = n.ramp(cells.outputs["Distance"], 0.0, 0.09)

    # Dorsal scutes: a coarse row of raised plates along the back and tail.
    scutes = n.new("ShaderNodeTexVoronoi", _feature="DISTANCE_TO_EDGE", _voronoi_dimensions="3D")
    scutes.inputs["Scale"].default_value = 1000.0 / (scale_mm * 2.6)
    n.link(shifted.outputs[0], scutes.inputs["Vector"])
    ridge = n.ramp(n.math("ABSOLUTE", x), 0.07, 0.0)
    plate = n.math("MULTIPLY", n.math("MULTIPLY", ridge, dorsal),
                   n.ramp(scutes.outputs["Distance"], 0.0, 0.12))

    # Folds: bands across the throat and behind the knees and ankles.
    folds_wave = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Z")
    folds_wave.inputs["Scale"].default_value = 28.0
    folds_wave.inputs["Distortion"].default_value = 3.5
    folds_wave.inputs["Detail"].default_value = 2.0
    n.link(shifted.outputs[0], folds_wave.inputs["Vector"])
    throat = n.math("MULTIPLY", belly, n.ramp(y, -0.35, -0.75))
    folds = n.math("MULTIPLY", throat, folds_wave.outputs["Fac"])

    # Height for bump: scale domes, grooves, plates and folds.
    dome = n.math("POWER", groove, 0.6)
    height = n.math("ADD", n.math("MULTIPLY", dome, 1.0), n.math("MULTIPLY", plate, 1.6))
    height = n.math("SUBTRACT", height, n.math("MULTIPLY", folds, 0.8))
    bump = n.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = appearance["scale_relief"]
    bump.inputs["Distance"].default_value = 0.004
    n.link(height, bump.inputs["Height"])

    # Markings: pattern style 0 = broken stripes, 1 = mottled spots, 2 = bold bands.
    style = appearance["pattern_style"]
    marks = _pattern(n, coords, x, y, z, style, offset)
    marks = n.math("MULTIPLY", marks, n.math("MULTIPLY", appearance["pattern_strength"],
                                                n.ramp(nz, -0.35, 0.35)))

    blotch = n.new("ShaderNodeTexNoise")
    blotch.inputs["Scale"].default_value = 3.2
    blotch.inputs["Detail"].default_value = 4.0
    n.link(shifted.outputs[0], blotch.inputs["Vector"])
    base = n.mix(dorsal, _color(appearance, "flank"), _color(appearance, "dorsal"))
    base = n.mix(n.math("MULTIPLY", n.ramp(blotch.outputs["Fac"], 0.35, 0.75), 0.35), base,
                 _color(appearance, "dorsal"))
    base = n.mix(belly, base, _color(appearance, "belly"))
    base = n.mix(marks, base, _color(appearance, "pattern"))
    accent = _accent_mask(n, x, y, z, nz, landmarks)
    base = n.mix(n.math("MULTIPLY", accent, appearance["accent_strength"]), base, _color(appearance, "accent"))
    # Per-scale value jitter and darker grooves keep the surface organic.
    jitter = n.math("MULTIPLY_ADD", tint.outputs["Distance"], 0.14, 0.90)
    base = n.mix(n.math("MULTIPLY", n.math("SUBTRACT", 1.0, groove), 0.22), base, (0.05, 0.045, 0.04, 1.0))
    shade = n.new("ShaderNodeMix")
    shade.data_type = "RGBA"
    shade.blend_type = "MULTIPLY"
    shade.inputs[0].default_value = 1.0
    n.link(base, shade.inputs[6])
    value = n.new("ShaderNodeCombineColor")
    for socket in value.inputs[:3]:
        n.link(jitter, socket)
    n.link(value.outputs[0], shade.inputs[7])
    color = shade.outputs[2]

    eye, rim, pupil = _eye_masks(n, coords, landmarks)
    mouth = _mouth_mask(n, y, z, nz, landmarks)
    color = n.mix(mouth, color, (0.36, 0.13, 0.12, 1.0))
    color = n.mix(eye, color, _color(appearance, "eye"))
    color = n.mix(n.math("MULTIPLY", rim, 0.65), color, (0.06, 0.035, 0.01, 1.0))
    color = n.mix(pupil, color, (0.012, 0.010, 0.008, 1.0))
    n.link(color, shader.inputs["Base Color"])

    rough = n.math("MULTIPLY_ADD", groove, -0.12, 0.86)
    rough = n.math("MULTIPLY_ADD", plate, -0.10, rough)
    rough = n.math("MULTIPLY_ADD", mouth, -0.35, rough)
    rough = n.math("MULTIPLY_ADD", eye, -0.72, rough, clamp=True)
    n.link(rough, shader.inputs["Roughness"])
    shader.inputs["Metallic"].default_value = 0.0
    n.link(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


def _pattern(n, coords, x, y, z, style, offset):
    warp = n.new("ShaderNodeTexNoise")
    warp.inputs["Scale"].default_value = 2.2
    warp.inputs["Detail"].default_value = 3.0
    n.link(coords, warp.inputs["Vector"])
    if style < 0.5:
        bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
        bands.inputs["Scale"].default_value = 4.2
        bands.inputs["Distortion"].default_value = 7.5
        bands.inputs["Detail"].default_value = 3.0
        n.link(coords, bands.inputs["Vector"])
        broken = n.math("MULTIPLY", n.ramp(bands.outputs["Fac"], 0.62, 0.86), n.ramp(warp.outputs["Fac"], 0.38, 0.55))
        return broken
    if style < 1.5:
        # Irregular blotches: noise-displaced, stretched along the body axis.
        bent = n.new("ShaderNodeVectorMath", _operation="MULTIPLY_ADD")
        n.link(warp.outputs["Color"], bent.inputs[0])
        bent.inputs[1].default_value = (0.18, 0.18, 0.18)
        n.link(coords, bent.inputs[2])
        stretched = n.new("ShaderNodeVectorMath", _operation="MULTIPLY")
        n.link(bent.outputs[0], stretched.inputs[0])
        stretched.inputs[1].default_value = (1.0, 0.55, 1.0)
        spots = n.new("ShaderNodeTexVoronoi", _feature="F1", _voronoi_dimensions="3D")
        spots.inputs["Scale"].default_value = 6.5
        spots.inputs["Randomness"].default_value = 1.0
        n.link(stretched.outputs[0], spots.inputs["Vector"])
        dark = n.ramp(spots.outputs["Distance"], 0.42, 0.24)
        return n.math("MULTIPLY", dark, n.ramp(warp.outputs["Fac"], 0.32, 0.52))
    bands = n.new("ShaderNodeTexWave", _wave_type="BANDS", _bands_direction="Y")
    bands.inputs["Scale"].default_value = 3.0
    bands.inputs["Distortion"].default_value = 2.5
    bands.inputs["Detail"].default_value = 1.0
    n.link(coords, bands.inputs["Vector"])
    return n.ramp(bands.outputs["Fac"], 0.55, 0.68)


def _distance_to(n, coords, point):
    delta = n.new("ShaderNodeVectorMath", _operation="DISTANCE")
    n.link(coords, delta.inputs[0])
    delta.inputs[1].default_value = tuple(point)
    return delta.outputs["Value"]


def _accent_mask(n, x, y, z, nz, landmarks):
    """Brow, crest and shoulder markings used by the bolder variants."""
    brow = n.ramp(z, landmarks["snout"][2] + 0.10, landmarks["snout"][2] + 0.14)
    head = n.ramp(y, landmarks["skull_base"][1] + 0.02, landmarks["skull_base"][1] - 0.10)
    crest = n.math("MULTIPLY", brow, head)
    return n.math("MULTIPLY", crest, n.ramp(nz, 0.1, 0.6))


def _eye_masks(n, coords, landmarks):
    """Eyeball, darker iris rim and a vertical slit pupil on the outward face."""
    eye_mask = rim_mask = pupil_mask = None
    radius = landmarks["eye_radius"]
    for center, pupil_center in landmarks["eyes"]:
        distance = _distance_to(n, coords, center)
        eye = n.ramp(distance, radius + 0.0035, radius + 0.0008)
        offset = n.new("ShaderNodeVectorMath", _operation="SUBTRACT")
        n.link(coords, offset.inputs[0])
        offset.inputs[1].default_value = tuple(pupil_center)
        parts = n.new("ShaderNodeSeparateXYZ")
        n.link(offset.outputs[0], parts.inputs[0])
        spread = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0), n.math("POWER", parts.outputs[2], 2.0))
        rim = n.math("MULTIPLY", n.ramp(spread, (radius * 0.55) ** 2, (radius * 0.85) ** 2), eye)
        slit = n.math("ADD", n.math("POWER", parts.outputs[1], 2.0),
                      n.math("MULTIPLY", n.math("POWER", parts.outputs[2], 2.0), 0.10))
        pupil = n.math("MULTIPLY", n.ramp(slit, (radius * 0.24) ** 2, (radius * 0.16) ** 2), eye)
        eye_mask = eye if eye_mask is None else n.math("MAXIMUM", eye_mask, eye)
        rim_mask = rim if rim_mask is None else n.math("MAXIMUM", rim_mask, rim)
        pupil_mask = pupil if pupil_mask is None else n.math("MAXIMUM", pupil_mask, pupil)
    return eye_mask, rim_mask, pupil_mask


def _mouth_mask(n, y, z, nz, landmarks):
    """Gums and palate: inside the lip cut, facing up or down rather than out."""
    low, high = landmarks["mouth_z"]
    inside = n.math("MULTIPLY", n.ramp(z, low - 0.022, low - 0.010), n.ramp(z, high + 0.022, high + 0.010))
    inside = n.math("MULTIPLY", inside, n.ramp(y, landmarks["mouth_corner_y"] + 0.012,
                                                 landmarks["mouth_corner_y"] - 0.004))
    facing = n.ramp(n.math("ABSOLUTE", nz), 0.45, 0.75)
    return n.math("MULTIPLY", inside, facing)


def keratin_material(appearance, tooth_height):
    """Claws take the recipe color; teeth (above `tooth_height`) are ivory."""
    material = bpy.data.materials.new("Theropod SR keratin")
    material.use_nodes = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    coords = n.new("ShaderNodeTexCoord").outputs["Object"]
    parts = n.new("ShaderNodeSeparateXYZ")
    n.link(coords, parts.inputs[0])
    streak = n.new("ShaderNodeTexNoise")
    streak.inputs["Scale"].default_value = 60.0
    n.link(coords, streak.inputs["Vector"])
    claw = _color(appearance, "claw")
    color = n.mix(n.ramp(streak.outputs["Fac"], 0.35, 0.7), claw, tuple(v * 0.55 for v in claw[:3]) + (1.0,))
    tooth = n.ramp(parts.outputs[2], tooth_height - 0.02, tooth_height)
    color = n.mix(tooth, color, tuple(_linear(v) for v in (0.88, 0.84, 0.72)) + (1.0,))
    n.link(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.36
    shader.inputs["Metallic"].default_value = 0.0
    return material


def runtime_material(images):
    """glTF-friendly material: base color, normal map and packed ORM."""
    material = bpy.data.materials.new("Theropod skin")
    material.use_nodes = True
    material.use_backface_culling = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    color = n.new("ShaderNodeTexImage")
    color.image = images["color"]
    n.link(color.outputs["Color"], shader.inputs["Base Color"])
    normal_image = n.new("ShaderNodeTexImage")
    normal_image.image = images["normal"]
    normal_map = n.new("ShaderNodeNormalMap")
    n.link(normal_image.outputs["Color"], normal_map.inputs["Color"])
    n.link(normal_map.outputs["Normal"], shader.inputs["Normal"])
    orm = n.new("ShaderNodeTexImage")
    orm.image = images["orm"]
    channels = n.new("ShaderNodeSeparateColor")
    n.link(orm.outputs["Color"], channels.inputs["Color"])
    n.link(channels.outputs["Green"], shader.inputs["Roughness"])
    n.link(channels.outputs["Blue"], shader.inputs["Metallic"])
    output = n.nodes.new("ShaderNodeGroup")
    output.node_tree = _gltf_output_group()
    n.link(channels.outputs["Red"], output.inputs["Occlusion"])
    return material


def _gltf_output_group():
    """The exporter reads occlusion from a group named glTF Material Output."""
    group = bpy.data.node_groups.get("glTF Material Output")
    if group is None:
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    return group


def new_image(name, size, color_space):
    image = bpy.data.images.new(name, width=size, height=size, alpha=False, float_buffer=False)
    image.colorspace_settings.name = color_space
    return image


def _bake_target(material, image):
    nodes = material.node_tree.nodes
    target = nodes.get("bake_target") or nodes.new("ShaderNodeTexImage")
    target.name = "bake_target"
    target.image = image
    nodes.active = target


def bake(runtime, sources, cage, maps):
    """Bake each map onto the runtime mesh's UVs.

    `maps` lists (image, bake type, pass filter, samples, from_sculpt). Sculpt
    maps trace from a per-vertex cage; occlusion is baked from the runtime
    mesh alone so the coincident sculpt cannot shadow it.
    """
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.seed = 0
    scene.render.bake.margin = BAKE_MARGIN
    scene.render.bake.margin_type = "EXTEND"
    bake_material = runtime.active_material
    for image, kind, passes, samples, from_sculpt in maps:
        bpy.ops.object.select_all(action="DESELECT")
        for obj in sources:
            obj.hide_render = not from_sculpt
            obj.select_set(from_sculpt)
        cage.hide_render = True
        runtime.select_set(True)
        bpy.context.view_layer.objects.active = runtime
        _bake_target(bake_material, image)
        scene.cycles.samples = samples
        options = {"type": kind, "margin": BAKE_MARGIN, "use_selected_to_active": from_sculpt}
        if from_sculpt:
            options.update(use_cage=True, cage_object=cage.name, max_ray_distance=0.0)
        if kind == "NORMAL":
            options["normal_space"] = "TANGENT"
        if passes:
            options["pass_filter"] = passes
        bpy.ops.object.bake(**options)


def pixels(image):
    data = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    return data.reshape(image.size[1], image.size[0], 4)


def store(image, array):
    image.pixels.foreach_set(np.ascontiguousarray(array, dtype=np.float32).ravel())
    image.update()


def downsample(array, size):
    factor = array.shape[0] // size
    return array.reshape(size, factor, size, factor, -1).mean(axis=(1, 3))


def _upsample(array, size):
    factor = size // array.shape[0]
    return np.repeat(np.repeat(array, factor, axis=0), factor, axis=1)


def finish(images, occlusion, roughness):
    """Compose ORM and fold part of the occlusion into the base color."""
    color = pixels(images["color"])
    ao = pixels(occlusion)[..., 0]
    ao_full = _upsample(ao, color.shape[0]) if ao.shape[0] != color.shape[0] else ao
    color[..., :3] *= (1.0 - COLOR_OCCLUSION) + COLOR_OCCLUSION * ao_full[..., None]
    store(images["color"], color)
    orm = np.ones((ORM_SIZE, ORM_SIZE, 4), dtype=np.float32)
    orm[..., 0] = downsample(ao[..., None], ORM_SIZE)[..., 0] if ao.shape[0] != ORM_SIZE else ao
    orm[..., 1] = downsample(pixels(roughness)[..., :1], ORM_SIZE)[..., 0]
    orm[..., 2] = 0.0
    store(images["orm"], orm)


def _png_rows(array):
    """Choose the cheapest PNG filter per row (types 0-4) on 8-bit RGB rows."""
    raw = array.astype(np.int16)
    left = np.zeros_like(raw)
    left[:, 3:] = raw[:, :-3]
    up = np.zeros_like(raw)
    up[1:] = raw[:-1]
    upper_left = np.zeros_like(raw)
    upper_left[1:, 3:] = raw[:-1, :-3]
    estimate = left + up - upper_left
    pa, pb, pc = np.abs(estimate - left), np.abs(estimate - up), np.abs(estimate - upper_left)
    paeth = np.where((pa <= pb) & (pa <= pc), left, np.where(pb <= pc, up, upper_left))
    candidates = np.stack((raw, raw - left, raw - up, raw - (left + up) // 2, raw - paeth)) % 256
    cost = np.abs(np.where(candidates > 127, candidates - 256, candidates)).sum(axis=2)
    choice = cost.argmin(axis=0)
    rows = candidates[choice, np.arange(raw.shape[0])].astype(np.uint8)
    return np.concatenate((choice.astype(np.uint8)[:, None], rows), axis=1)


def png_bytes(array):
    """Encode linear-stored image pixels (rows bottom-up, RGBA floats) as RGB PNG."""
    rgb = np.clip(np.rint(array[::-1, :, :3] * 255.0), 0, 255).astype(np.uint8)
    height, width = rgb.shape[:2]
    filtered = _png_rows(rgb.reshape(height, width * 3))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(filtered.tobytes(), 9)) + chunk(b"IEND", b""))


def pack(images):
    """Embed each image as a deterministic, maximally compressed PNG."""
    with TemporaryDirectory() as temporary:
        for name, image in list(images.items()):
            path = Path(temporary) / f"{name}.png"
            path.write_bytes(png_bytes(pixels(image)))
            loaded = bpy.data.images.load(str(path))
            loaded.colorspace_settings.name = image.colorspace_settings.name
            loaded.name = image.name
            loaded.pack()
            image.user_remap(loaded)
            bpy.data.images.remove(image)
            images[name] = loaded
    return images
