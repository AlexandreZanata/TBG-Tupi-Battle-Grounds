"""Bake a sculpt's procedural material onto a runtime mesh as glTF textures (ART-009).

Base color, tangent-space normal and roughness are traced from the sculpt
through a cage; occlusion is baked from the runtime mesh alone. Images are
stored as deterministic, maximally compressed PNG files and embedded.
"""

import os
import struct
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

BAKE_MARGIN = 16
# Fraction of baked occlusion multiplied into the base color, so crevices
# read under ambient light without turning narrow folds into pitch-black voids.
COLOR_OCCLUSION = 0.36
# Floor applied to baked AO so deep lips, nostrils and joint creases keep
# warm shadow depth instead of collapsing to pure black (0.0).
AO_FLOOR = 0.24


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


def linear(value):
    return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4


def color(appearance, key):
    """Recipes author display (sRGB) colors; shader inputs are linear."""
    return tuple(linear(appearance[f"{key}_{channel}"]) for channel in ("r", "g", "b")) + (1.0,)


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


def _select_device(scene):
    """Use the default CPU bake, or explicitly opt one factory invocation into OptiX."""
    backend = os.environ.get("TBG_SCULPT_BAKE_DEVICE", "CPU")
    if backend == "CPU":
        scene.cycles.device = "CPU"
        return
    if backend != "OPTIX":
        raise ValueError(f"Unsupported sculpt bake device: {backend}")
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = backend
    devices = preferences.get_devices_for_type(backend)
    if not any(device.type == backend for device in devices):
        raise RuntimeError("The requested OptiX device is unavailable")
    for device in devices:
        device.use = device.type == backend
    scene.cycles.device = "GPU"


def bake(runtime, sources, cage, maps):
    """Bake each map onto the runtime mesh's UVs.

    `maps` lists (image, bake type, pass filter, samples, from_sculpt). Sculpt
    maps trace from a per-vertex cage; occlusion is baked from the runtime
    mesh alone so the coincident sculpt cannot shadow it.
    """
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    _select_device(scene)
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


def _heal_backfaces(images, roughness):
    """Replace any rare backface/ray-miss texels (tangent normal Z <= 0.06)
    with nearest valid neighbor values so cages never leave black or inverted
    normal smudges on tight seams or lip creases.
    """
    normal = pixels(images["normal"])
    # Untouched Cycles background is neutral (0.5, 0.5, 1.0); valid hits have
    # blue > 0.53 (tangent Z > 0.06). Backface hits drop below 0.53.
    bad = normal[..., 2] < 0.53
    if not bad.any():
        return
    color = pixels(images["color"])
    rough = pixels(roughness)
    valid = ~bad
    # Iteratively dilate valid neighboring texels into bad holes (up to 12 px).
    for _ in range(12):
        if not bad.any():
            break
        acc_c = np.zeros_like(color)
        acc_n = np.zeros_like(normal)
        acc_r = np.zeros_like(rough)
        count = np.zeros(bad.shape, dtype=np.float32)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            v = np.roll(np.roll(valid, dy, axis=0), dx, axis=1)
            mask = (v & bad)[..., None]
            acc_c += np.where(mask, np.roll(np.roll(color, dy, axis=0), dx, axis=1), 0.0)
            acc_n += np.where(mask, np.roll(np.roll(normal, dy, axis=0), dx, axis=1), 0.0)
            acc_r += np.where(mask, np.roll(np.roll(rough, dy, axis=0), dx, axis=1), 0.0)
            count += (v & bad).astype(np.float32)
        fill = count > 0.0
        if not fill.any():
            break
        inv = np.where(fill, 1.0 / np.maximum(count, 1.0), 0.0)[..., None]
        color = np.where(fill[..., None], acc_c * inv, color)
        normal = np.where(fill[..., None], acc_n * inv, normal)
        rough = np.where(fill[..., None], acc_r * inv, rough)
        valid |= fill
        bad &= ~fill
    # Fallback for any isolated bad texel: neutral normal and safe roughness.
    if bad.any():
        normal[bad] = (0.5, 0.5, 1.0, 1.0)
    # Re-normalize healed tangent-space normals.
    vec = normal[..., :3] * 2.0 - 1.0
    length = np.maximum(np.linalg.norm(vec, axis=-1, keepdims=True), 1e-6)
    normal[..., :3] = np.clip((vec / length) * 0.5 + 0.5, 0.0, 1.0)
    store(images["color"], color)
    store(images["normal"], normal)
    store(roughness, rough)


def finish(images, occlusion, roughness):
    """Compose ORM, clamp AO floor, heal backface hits and fold soft AO into color."""
    _heal_backfaces(images, roughness)
    color = pixels(images["color"])
    raw_ao = np.clip(pixels(occlusion)[..., 0], 0.0, 1.0)
    ao = AO_FLOOR + (1.0 - AO_FLOOR) * raw_ao
    ao_full = _upsample(ao, color.shape[0]) if ao.shape[0] != color.shape[0] else ao
    color[..., :3] *= (1.0 - COLOR_OCCLUSION) + COLOR_OCCLUSION * ao_full[..., None]
    store(images["color"], color)
    size = images["orm"].size[0]
    orm = np.ones((size, size, 4), dtype=np.float32)
    orm[..., 0] = downsample(ao[..., None], size)[..., 0] if ao.shape[0] != size else ao
    orm[..., 1] = downsample(pixels(roughness)[..., :1], size)[..., 0]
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


def images(size):
    """Color and normal at `size`, packed occlusion/roughness/metallic at half."""
    return {
        "color": new_image("color", size, "sRGB"),
        "normal": new_image("normal", size, "Non-Color"),
        "orm": new_image("orm", size // 2, "Non-Color"),
    }


def uniform_cage(body, distance, rigid=(), rigid_distance=0.0015):
    """A copy of `body` inflated along its normals; `rigid` vertices barely move."""
    cage = bpy.data.objects.new("bake_cage", body.data.copy())
    bpy.context.collection.objects.link(cage)
    normals = [vertex.normal.copy() for vertex in cage.data.vertices]
    distances = distance if callable(distance) else (lambda index, point: distance)
    for index, vertex in enumerate(cage.data.vertices):
        extrude = rigid_distance if index in rigid else distances(index, vertex.co)
        vertex.co = vertex.co + normals[index] * extrude
    return cage


def bake_maps(body, sources, cage, maps, ao_distance, ao_size=None):
    """Bake every map, compose ORM, drop the bake target and embed the PNGs."""
    color_size = maps["color"].size[0]
    roughness = new_image("bake_roughness", color_size, "Non-Color")
    occlusion = new_image("bake_occlusion", ao_size or maps["orm"].size[0], "Non-Color")
    bpy.context.scene.world = bpy.data.worlds.new("bake")
    bpy.context.scene.world.light_settings.distance = ao_distance
    bake(body, sources, cage, [
        (maps["normal"], "NORMAL", None, 4, True),
        (maps["color"], "DIFFUSE", {"COLOR"}, 4, True),
        (roughness, "ROUGHNESS", None, 4, True),
        (occlusion, "AO", None, 32, False),
    ])
    finish(maps, occlusion, roughness)
    nodes = body.active_material.node_tree.nodes
    nodes.remove(nodes["bake_target"])
    for image in (roughness, occlusion):
        bpy.data.images.remove(image)
    return pack(maps)
