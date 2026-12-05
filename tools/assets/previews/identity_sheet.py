"""Contact sheets of the Living Identity family (ART-016 evidence), rendered from the published files.

The sheet imports `identity_human/lod0.glb`, applies `identity.bin` targets and module anchors the way
the client bakes a look (positions only, at rest), composes overlay layers from `layers.png` through
the tint mask's skin weight, and renders tiles with Cycles on the CPU into one JPEG.

blender --background --factory-startup --python identity_sheet.py -- <assets dir> <sheet> <out.jpg>
"""

import json
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generators.identity import sidecar  # noqa: E402
from identity_looks import BODY_SLIDERS, CATALOG, COMBOS, body_mix, face_mix  # noqa: E402

HAIR = (0.10, 0.065, 0.045)
INK = (0.12, 0.16, 0.20)
# The client's lip tone from the skin tone, and its luminance knee for light tones
# (tbg-world-client appearance/material.rs: LIP_FROM_SKIN, SKIN_KNEE, SKIN_ABOVE_KNEE).
LIP_FROM_SKIN = (0.8, 0.5, 0.56)
SKIN_KNEE = (0.35, 0.5)
LAYER_COLORS = {"brow": HAIR, "stubble": HAIR, "scalp": HAIR, "scar": (0.86, 0.56, 0.50), "paint": (0.55, 0.17, 0.08),
                "tattoo": INK, "freckles": (0.42, 0.24, 0.14), "wrinkles": (0.30, 0.17, 0.12)}


class Family:
    def __init__(self, assets):
        self.assets = Path(assets)
        root = self.assets / "characters/identity_human"
        header, area = sidecar.read((root / "identity.bin").read_bytes())
        self.header, self.area = header, area
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(root / "lod0.glb"))
        self.body = bpy.data.objects["body"]
        # The expression morphs import as shape keys, whose basis would hide the target positions written
        # below; at rest every morph weight is zero, so dropping them keeps the rest surface.
        if self.body.data.shape_keys:
            self.body.shape_key_clear()
        for obj in bpy.data.objects:
            if obj.type == "ARMATURE":
                # The importer poses the first clip; looks are judged at rest, as the client bakes them.
                obj.data.pose_position = "REST"
        mesh = self.body.data
        self.base = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", self.base)
        self.base = self.base.reshape(-1, 3)
        if len(self.base) != header["lods"][0]["vertices"]:
            raise ValueError("the importer changed the LOD 0 vertex count")
        self.dense = {}
        self.modules = {}
        self.layer_strip = None
        self.layer_index = {item["id"]: item["index"] for item in header["layers"]}
        self.material = self._material(root)

    def delta(self, name):
        """Dense LOD 0 position delta of one target in Blender space."""
        if name not in self.dense:
            entries = sidecar.target_entries(self.header, self.area, name, 0)
            delta = np.zeros_like(self.base)
            moved = entries["position"].astype(np.float32) * sidecar.POSITION_UNIT_M
            delta[entries["index"]] = np.stack((moved[:, 0], -moved[:, 2], moved[:, 1]), axis=1)
            self.dense[name] = delta
        return self.dense[name]

    def displacement(self, weights):
        total = np.zeros_like(self.base)
        for name, weight in weights.items():
            total += self.delta(name) * weight
        return total

    def shape(self, weights, height=1.75):
        total = self.displacement(weights)
        self.body.data.vertices.foreach_set("co", (self.base + total).ravel())
        self.body.data.update()
        for obj, base, anchors in self.modules.values():
            obj.data.vertices.foreach_set("co", (base + total[anchors]).ravel())
            obj.data.update()
        scale = height / 1.75
        for obj in bpy.data.objects:
            if obj.parent is None and obj.type != "CAMERA" and obj.type != "LIGHT":
                obj.scale = (scale, scale, scale)

    def _material(self, root):
        material = self.body.active_material
        tree = material.node_tree
        shader = tree.nodes["Principled BSDF"]
        base_link = shader.inputs["Base Color"].links[0]
        atlas = base_link.from_socket
        mask_image = bpy.data.images.load(str(root / "mask.png"))
        mask_image.colorspace_settings.name = "Non-Color"
        uv0 = tree.nodes.new("ShaderNodeUVMap")
        uv0.uv_map = self.body.data.uv_layers[0].name
        mask = tree.nodes.new("ShaderNodeTexImage")
        mask.image = mask_image
        tree.links.new(uv0.outputs["UV"], mask.inputs["Vector"])
        uv1 = tree.nodes.new("ShaderNodeUVMap")
        uv1.uv_map = self.body.data.uv_layers[1].name
        layer = tree.nodes.new("ShaderNodeTexImage")
        layer.name = "overlay_layer"
        layer.interpolation = "Linear"
        tree.links.new(uv1.outputs["UV"], layer.inputs["Vector"])
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(mask.outputs["Color"], split.inputs["Color"])
        weight = tree.nodes.new("ShaderNodeMath")
        weight.operation = "MULTIPLY"
        tree.links.new(layer.outputs["Color"], weight.inputs[0])
        tree.links.new(split.outputs["Red"], weight.inputs[1])
        reference = self.header["reference"]
        skin = self._recolor(tree, atlas, reference["skin_linear"])
        lip = self._recolor(tree, atlas, reference["lip_linear"])
        toned = self._tone_mix(tree, atlas, skin.outputs[0], split.outputs["Red"])
        toned = self._tone_mix(tree, toned, lip.outputs[0], split.outputs["Blue"])
        self.tones = (skin, lip)
        mix = tree.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.name = "overlay_mix"
        tree.links.new(weight.outputs[0], mix.inputs["Factor"])
        tree.links.new(toned, mix.inputs["A"])
        tree.links.new(mix.outputs["Result"], shader.inputs["Base Color"])
        self.overlay = (layer, mix)
        self._set_layer(None, (0, 0, 0))
        return material

    @staticmethod
    def _recolor(tree, atlas, reference):
        """`tone * clamp(atlas / reference, 0, 2.2)` as human_skin.wesl recolours; the tone is set per tile."""
        node = atlas
        for operation, value in (("DIVIDE", [max(c, 1e-3) for c in reference]), ("MAXIMUM", (0.0,) * 3),
                                 ("MINIMUM", (2.2,) * 3), ("MULTIPLY", (1.0,) * 3)):
            math = tree.nodes.new("ShaderNodeVectorMath")
            math.operation = operation
            tree.links.new(node, math.inputs[0])
            math.inputs[1].default_value = value
            node = math.outputs[0]
        return math

    def _tone_mix(self, tree, base, toned, channel):
        """Mix the recoloured colour in by a mask channel while a tone is set (factor 0 otherwise)."""
        gate = tree.nodes.new("ShaderNodeMath")
        gate.operation = "MULTIPLY"
        gate.name = "tone_gate"
        tree.links.new(channel, gate.inputs[0])
        gate.inputs[1].default_value = 0.0
        mix = tree.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        tree.links.new(gate.outputs[0], mix.inputs["Factor"])
        tree.links.new(base, mix.inputs["A"])
        tree.links.new(toned, mix.inputs["B"])
        self.gates = getattr(self, "gates", []) + [gate]
        return mix.outputs["Result"]

    def set_tone(self, srgb):
        """Recolour the skin like the client for a catalog `#rrggbb` tone; None shows the atlas as painted."""
        if srgb is None:
            for gate in self.gates:
                gate.inputs[1].default_value = 0.0
            return
        value = [int(srgb[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in value]
        luminance = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
        if luminance > SKIN_KNEE[0]:
            linear = [c * (SKIN_KNEE[0] + (luminance - SKIN_KNEE[0]) * SKIN_KNEE[1]) / luminance for c in linear]
        skin, lip = self.tones
        skin.inputs[1].default_value = linear
        lip.inputs[1].default_value = [c * f for c, f in zip(linear, LIP_FROM_SKIN)]
        for gate in self.gates:
            gate.inputs[1].default_value = 1.0

    def _layer_image(self, index):
        if self.layer_strip is None:
            image = bpy.data.images.load(str(self.assets / "characters/identity_human/layers.png"))
            width, height = image.size
            pixels = np.empty(width * height * 4, dtype=np.float32)
            image.pixels.foreach_get(pixels)
            # Blender rows run bottom-up; layer 0 is the top square of the strip.
            self.layer_strip = pixels.reshape(height, width, 4)[::-1, :, 0].copy()
            bpy.data.images.remove(image)
        width = self.layer_strip.shape[1]
        square = self.layer_strip[index * width:(index + 1) * width][::-1]
        name = f"layer_{index}"
        image = bpy.data.images.get(name) or bpy.data.images.new(name, width, width, float_buffer=False)
        image.colorspace_settings.name = "Non-Color"
        rgba = np.repeat(square[..., None], 4, axis=2)
        rgba[..., 3] = 1
        image.pixels.foreach_set(rgba.ravel())
        image.update()
        return image

    def _set_layer(self, layer_id, color):
        node, mix = self.overlay
        if layer_id is None or layer_id not in self.layer_index:
            node.image = None
            mix.inputs["B"].default_value = (0, 0, 0, 1)
            mix.inputs["Factor"].default_value = 0
            return
        node.image = self._layer_image(self.layer_index[layer_id])
        mix.inputs["B"].default_value = (*color, 1)

    def set_layer(self, layer_id):
        group = (layer_id or "").split(".")[0]
        self._set_layer(layer_id, LAYER_COLORS.get(group, HAIR))

    def wear(self, module_ids):
        for key in list(self.modules):
            if key not in module_ids:
                obj = self.modules.pop(key)[0]
                bpy.data.objects.remove(obj)
        for module_id in module_ids:
            if module_id in self.modules:
                continue
            record = next(item for item in self.header["modules"] if item["id"] == module_id)
            lod = next(item for item in record["lods"] if item["lod"] == 0)
            anchors = np.frombuffer(self.area, "<u4", lod["vertices"], lod["anchors"]["offset"]).astype(int)
            before = set(bpy.data.objects)
            path = self.assets / "equipment" / record["asset"] / "lod0.glb"
            bpy.ops.import_scene.gltf(filepath=str(path))
            added = [obj for obj in bpy.data.objects if obj not in before]
            mesh = next(obj for obj in added if obj.type == "MESH")
            for obj in added:
                if obj.type != "MESH":
                    bpy.data.objects.remove(obj)
            mesh.parent = None
            base = np.empty(len(mesh.data.vertices) * 3, dtype=np.float32)
            mesh.data.vertices.foreach_get("co", base)
            for slot in mesh.material_slots:
                shader = slot.material.node_tree.nodes.get("Principled BSDF")
                if shader:
                    tint = slot.material.node_tree.nodes.new("ShaderNodeMix")
                    tint.data_type = "RGBA"
                    tint.blend_type = "MULTIPLY"
                    tint.inputs["Factor"].default_value = 1.0
                    tint.inputs["B"].default_value = (*HAIR, 1)
                    links = shader.inputs["Base Color"].links
                    if links:
                        slot.material.node_tree.links.new(links[0].from_socket, tint.inputs["A"])
                    else:
                        tint.inputs["A"].default_value = shader.inputs["Base Color"].default_value
                    slot.material.node_tree.links.new(tint.outputs["Result"], shader.inputs["Base Color"])
            self.modules[module_id] = (mesh, base.reshape(-1, 3), anchors)


VIEWS = {
    "front": ((0, -1, 0.0), 0.95, 2.0, True),
    "side": ((1, 0, 0.0), 0.95, 2.0, True),
    "back": ((0, 1, 0.0), 0.95, 2.0, True),
    "face": ((0, -1, 0.05), 1.645, 0.27, True),
    "face34": ((0.75, -1, 0.08), 1.645, 0.28, True),
    "face_side": ((1, 0, 0.03), 1.645, 0.30, True),
    "head_back": ((0.3, 1, 0.25), 1.62, 0.42, True),
    "torso": ((0, -1, 0.0), 1.22, 0.95, True),
    "torso_side": ((1, 0, 0.0), 1.22, 0.95, True),
    "arm": ((0.4, -1, 0.1), 1.15, 0.9, True),
    # The left arm in A pose, seen from the front and above (tattoos sit on its front-top).
    "arm_left": ((0.1, -1, 0.55), (0.43, 0.0, 1.16), 0.60, True),
}


class Stage:
    def __init__(self, tile):
        scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        scene.cycles.device = "CPU"
        scene.cycles.samples = 16
        scene.cycles.use_denoising = True
        scene.render.resolution_x, scene.render.resolution_y = tile
        scene.render.image_settings.file_format = "PNG"
        scene.world = bpy.data.worlds.new("sheet")
        scene.world.use_nodes = True
        background = scene.world.node_tree.nodes["Background"]
        background.inputs["Color"].default_value = (0.62, 0.64, 0.68, 1.0)
        background.inputs["Strength"].default_value = 0.8
        self.camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        scene.collection.objects.link(self.camera)
        scene.camera = self.camera
        for name, rotation, energy in (("key", (0.9, 0.2, 0.6), 3.2), ("fill", (1.1, 0.0, -1.2), 1.0),
                                       ("rim", (-0.6, 0.0, 3.0), 1.4)):
            light = bpy.data.objects.new(name, bpy.data.lights.new(name, "SUN"))
            light.data.energy = energy
            light.rotation_euler = rotation
            scene.collection.objects.link(light)
        self.text = bpy.data.objects.new("label", bpy.data.curves.new("label", "FONT"))
        scene.collection.objects.link(self.text)
        self.text.parent = self.camera
        material = bpy.data.materials.new("label")
        material.use_nodes = True
        emission = material.node_tree.nodes.new("ShaderNodeEmission")
        emission.inputs["Color"].default_value = (0.02, 0.02, 0.02, 1)
        material.node_tree.links.new(emission.outputs[0], material.node_tree.nodes["Material Output"].inputs[0])
        self.text.data.materials.append(material)

    def render(self, view, label, path, scale=1.0):
        offset, center_z, size, ortho = VIEWS[view]
        direction = Vector(offset).normalized()
        camera = self.camera
        camera.data.type = "ORTHO"
        camera.data.ortho_scale = size * scale
        center = Vector(center_z if isinstance(center_z, tuple) else (0, 0, center_z)) * scale
        camera.location = center + direction * 4
        camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        camera.data.clip_end = 10
        scene = bpy.context.scene
        rx, ry = scene.render.resolution_x, scene.render.resolution_y
        span = size * scale
        width, height = (span * rx / ry, span) if ry >= rx else (span, span * ry / rx)
        self.text.data.body = label
        self.text.data.size = span * 0.045
        self.text.location = (-width / 2 + 0.03 * span, -height / 2 + 0.03 * span, -1)
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)


def compose(paths, columns, out):
    tiles = []
    for path in paths:
        image = bpy.data.images.load(str(path))
        pixels = np.empty(image.size[0] * image.size[1] * 4, dtype=np.float32)
        image.pixels.foreach_get(pixels)
        tiles.append(pixels.reshape(image.size[1], image.size[0], 4))
        bpy.data.images.remove(image)
    height, width = tiles[0].shape[:2]
    rows = -(-len(tiles) // columns)
    sheet = np.ones((rows * height, columns * width, 4), dtype=np.float32)
    for index, tile in enumerate(tiles):
        row, column = divmod(index, columns)
        # Blender rows run bottom-up: the first tile goes to the top row.
        top = (rows - 1 - row) * height
        sheet[top:top + height, column * width:(column + 1) * width] = tile
    image = bpy.data.images.new("sheet", columns * width, rows * height)
    image.pixels.foreach_set(sheet.ravel())
    scene = bpy.context.scene
    scene.render.image_settings.file_format = "JPEG"
    scene.render.image_settings.quality = 82
    image.save_render(str(out), scene=scene)


def catalog():
    return json.loads(CATALOG.read_text(encoding="utf-8"))


def tiles_for(sheet):
    """(view, label, body weights, height, modules, layer[, skin tone]) per tile, and the column count."""
    data = catalog()
    tiles = []
    if sheet == "neutral":
        for view in ("front", "side", "back", "face", "face34", "face_side"):
            tiles.append((view, view, {}, 1.75, (), None))
        return tiles, 6, (320, 480)
    if sheet.startswith("body"):
        view = sheet.split("_")[1] if "_" in sheet else "front"
        for frame in (0, 1):
            for label, combo in COMBOS.items():
                weights = body_mix(**combo)
                if frame:
                    weights["body.frame+"] = 1.0
                tiles.append((view, f"{'F' if frame else 'M'} {label}", weights, 1.75, (), None))
        return tiles, 8, (256, 480)
    if sheet.startswith("targets_body"):
        view = "side" if sheet.endswith("side") else "front"
        tiles.append((view, "neutral", {}, 1.75, (), None))
        for name in ("frame",) + BODY_SLIDERS:
            for sign in ("+", "-"):
                if name == "frame" and sign == "-":
                    continue
                tiles.append((view, f"{name}{sign}", {f"body.{name}{sign}": 1.0}, 1.75, (), None))
        return tiles, 8, (256, 480)
    if sheet.startswith("targets_face"):
        view = "face34" if sheet.endswith("34") else "face"
        for name in data["face_sliders"]:
            for sign in ("+", "-"):
                tiles.append((view, f"{name}{sign}", {f"face.{name}{sign}": 1.0}, 1.75, (), None))
        return tiles, 9, (240, 280)
    if sheet == "torso_compare":
        names = ("neutral", "frame+", "mass+", "mass-", "fat+", "fat-", "muscle+", "muscle-", "chest+", "belly+",
                 "waist-", "hips+")
        for view in ("torso", "torso_side"):
            for name in names:
                weights = {} if name == "neutral" else {f"body.{name}": 1.0}
                tiles.append((view, name, weights, 1.75, (), None))
        return tiles, 12, (200, 260)
    if sheet == "face_shapes":
        for shape in data["face_shapes"]:
            for view in ("face", "face34"):
                tiles.append((view, shape["id"], face_mix(shape["face"]), 1.75, (), None))
        return tiles, 8, (240, 280)
    if sheet == "lineup":
        for label, height, combo, frame in (("1.50 thin", 1.50, COMBOS["frail"], 0), ("1.50 heavy", 1.50, COMBOS["heavy soft"], 1),
                                            ("1.75", 1.75, {}, 0), ("1.75 F", 1.75, {}, 1),
                                            ("2.00 thin", 2.00, COMBOS["frail"], 1), ("2.00 heavy", 2.00, COMBOS["all plus"], 0)):
            weights = body_mix(**combo)
            if frame:
                weights["body.frame+"] = 1.0
            tiles.append(("front", label, weights, height, (), None))
        return tiles, 6, (256, 560)
    if sheet in ("hair", "hair_back"):
        view = "face34" if sheet == "hair" else "head_back"
        for style in data["hair_styles"]:
            modules = () if style["id"] in ("shaved", "buzz") else (f"hair.{style['id']}",)
            tiles.append((view, style["id"], {}, 1.75, modules, f"scalp.{style['id']}"))
        return tiles, 8, (240, 280)
    if sheet == "beards":
        for style in data["beard_styles"][1:]:
            modules = () if "stubble" in style["id"] else (f"beard.{style['id']}",)
            tiles.append(("face34", style["id"], {}, 1.75, modules, f"stubble.{style['id']}"))
        return tiles, 6, (240, 280)
    group = {"brows": ("brow", "brow_styles"), "scars": ("scar", "scars"), "tattoos": ("tattoo", "tattoos")}
    if sheet in group:
        prefix, key = group[sheet]
        for item in data[key]:
            if item["id"] == "none":
                continue
            layer = f"{prefix}.{item['id']}"
            view = "face34" if prefix != "tattoo" else "arm_left"
            tiles.append((view, item["id"], {}, 1.75, (), layer))
        return tiles, 6, (240, 280) if prefix != "tattoo" else (360, 300)
    if sheet == "paints":
        patterns = sorted({item["pattern"] for item in data["paints"] if item.get("pattern")})
        for pattern in patterns:
            tiles.append(("face", pattern, {}, 1.75, (), f"paint.{pattern}"))
        return tiles, 7, (240, 280)
    if sheet == "scalp":
        for layer in ("scalp.shaved", "scalp.buzz", "scalp.hairline"):
            for view in ("face34", "face_side", "head_back"):
                tiles.append((view, layer, {}, 1.75, (), layer))
        return tiles, 3, (400, 440)
    if sheet == "skin_tones":
        # The lightest and darkest catalog tones recoloured like the client, bare and under a buzz cut.
        tones = data["skin_tones"]
        for tone in (tones[0], tones[-1]):
            for layer in (None, "scalp.buzz"):
                for view in ("face34", "face_side", "head_back"):
                    tiles.append((view, f"{tone['id']} {layer or 'bare'}", {}, 1.75, (), layer, tone["srgb"]))
        return tiles, 6, (320, 360)
    if sheet == "skin_layers":
        for layer, view in (("freckles", "face"), ("freckles", "face34"), ("wrinkles", "face"), ("wrinkles", "face34"),
                            ("scalp.shaved", "face34"), ("scalp.buzz", "face34"), ("scalp.hairline", "face34"),
                            ("scalp.buzz", "head_back")):
            tiles.append((view, layer, {}, 1.75, (), layer))
        return tiles, 8, (240, 280)
    raise ValueError(f"unknown sheet {sheet}")


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    assets, sheet, out = Path(args[0]), args[1], Path(args[2])
    family = Family(assets)
    tiles, columns, size = tiles_for(sheet)
    stage = Stage(size)
    work = out.with_suffix("")
    work.mkdir(parents=True, exist_ok=True)
    paths = []
    for index, tile in enumerate(tiles):
        view, label, weights, height, modules, layer = tile[:6]
        family.set_tone(tile[6] if len(tile) > 6 else None)
        family.wear(modules)
        family.shape(weights, height)
        family.set_layer(layer)
        path = work / f"{index:03d}.png"
        # The line-up keeps one camera so heights compare; other sheets frame each tile alike.
        stage.render(view, label, path, 1.15 if sheet == "lineup" else 1.0)
        paths.append(path)
    compose(paths, columns, out)


if __name__ == "__main__":
    main()
