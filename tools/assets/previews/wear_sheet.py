"""Contact sheets of the human wear modules (ART-017 evidence), baked the way the client dresses a look.

The canonical is shaped by `identity.bin` targets; each wear module is placed by its anchors (`fit.bin`
beside the module, the record the canonical copies into `identity.bin`), body triangles in the worn
pieces' hidden regions are dropped (all three vertices dominated by a hidden joint), hair is dropped when
a piece hides it, and a dye multiplies the base colour where the metallic-roughness R channel is 1.
Tiles are rendered with Cycles on the CPU into one JPEG.

blender --background --factory-startup --python wear_sheet.py -- <assets dir> <sheet> <out.jpg> [<dev dir>]

Sheets: `set:<set>` (front, three-quarter, back on the canonical), `bodies:<set>` (thin, heavy, muscular,
1.50 m and 2.00 m, both frames), `pieces:<id,id,...>` (one piece per tile), `dyes:<id>`, `look:<id,id,...>`.
"""

import json
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from generators.identity.wear import catalog, fitfile  # noqa: E402
from identity_looks import COMBOS, body_mix  # noqa: E402
from identity_sheet import VIEWS, Family, Stage, compose  # noqa: E402

VIEWS.update({
    "three_quarter": ((0.85, -1, 0.06), 0.95, 2.0, True),
    "three_quarter_back": ((-0.8, 1, 0.1), 0.95, 2.0, True),
    "head34": ((0.8, -1, 0.15), 1.58, 0.55, True),
    "upper34": ((0.8, -1, 0.1), 1.25, 1.0, True),
    "lower34": ((0.8, -1, 0.05), 0.55, 1.1, True),
    "hip34": ((0.9, -0.6, 0.1), 0.95, 0.75, True),
    "back_close": ((0.25, 1, 0.12), 1.2, 1.1, True),
    "hand": ((0.3, -1, 0.2), (0.60, 0.0, 0.98), 0.32, True),
    "hand_back": ((0.6, 0.6, 0.5), (0.60, 0.0, 0.98), 0.32, True),
})
SETS = ("explorer", "hunter", "herbalist", "guardian", "ancestral_bone", "colossus", "war")
HAIR_STYLE = "short_crop"
BODIES = (("thin", 1.75, COMBOS["frail"]), ("heavy", 1.75, COMBOS["heavy soft"]),
          ("muscular", 1.75, COMBOS["lean strong"]), ("short", 1.50, {}), ("tall", 2.00, {}))


class Wardrobe(Family):
    """The identity family plus wear modules, body-triangle hiding and dye tints."""

    def __init__(self, assets, dev=None):
        super().__init__(assets)
        self.dev = Path(dev) if dev else None
        mesh = self.body.data
        names = {group.index: group.name for group in self.body.vertex_groups}
        self.dominant = np.array([names[max(v.groups, key=lambda g: g.weight).group] if len(v.groups) else "root"
                                  for v in mesh.vertices])
        self.faces = [tuple(p.vertices) for p in mesh.polygons]
        hidden = bpy.data.materials.new("hidden")
        hidden.use_nodes = True
        tree = hidden.node_tree
        transparent = tree.nodes.new("ShaderNodeBsdfTransparent")
        tree.links.new(transparent.outputs[0], tree.nodes["Material Output"].inputs[0])
        mesh.materials.append(hidden)
        self.worn = {}

    def _module_dir(self, item_id):
        asset = catalog.asset_id(item_id)
        if self.dev and (self.dev / asset / "lod0.glb").is_file():
            return self.dev / asset
        return self.assets / "equipment" / asset

    def _import(self, directory):
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(directory / "lod0.glb"))
        added = [obj for obj in bpy.data.objects if obj not in before]
        # The importer adds an icosphere as the bone display shape; the module is the skinned mesh.
        mesh = max((obj for obj in added if obj.type == "MESH"), key=lambda obj: len(obj.data.vertices))
        for obj in added:
            if obj is not mesh:
                bpy.data.objects.remove(obj)
        mesh.parent = None
        mesh.modifiers.clear()
        return mesh

    def dress(self, item_ids, dyes=None):
        """Wear exactly these items (and the evidence hair unless one hides it)."""
        items = [catalog.wearables()[item_id] for item_id in item_ids]
        wanted = {f"wear.{item_id}" for item_id in item_ids}
        for key in [key for key in self.modules if key.startswith("wear.") and key not in wanted]:
            bpy.data.objects.remove(self.modules.pop(key)[0])
        for item in items:
            key = f"wear.{item['id']}"
            if key not in self.modules:
                directory = self._module_dir(item["id"])
                _, lods = fitfile.load(directory / fitfile.NAME)
                mesh = self._import(directory)
                base = np.empty(len(mesh.data.vertices) * 3, dtype=np.float32)
                mesh.data.vertices.foreach_get("co", base)
                anchors = lods[0][0].astype(int)
                if len(anchors) != len(mesh.data.vertices):
                    raise ValueError(f"{item['id']}: {len(anchors)} anchors for {len(mesh.data.vertices)} vertices")
                self.modules[key] = (mesh, base.reshape(-1, 3), anchors)
            self._tint(self.modules[key][0], (dyes or {}).get(item["id"]))
        hide_hair = any(item["wear"]["hair"] == "hide" for item in items)
        hair = [] if hide_hair else [f"hair.{HAIR_STYLE}"]
        keep = [key for key in self.modules if key.startswith("wear.")]
        self.wear(hair + keep)
        self._hide({joint for item in items for joint in catalog.hidden_joints(item)})

    def _hide(self, joints):
        hidden = np.isin(self.dominant, list(joints)) if joints else np.zeros(len(self.dominant), dtype=bool)
        flags = [1 if all(hidden[v] for v in face) else 0 for face in self.faces]
        self.body.data.polygons.foreach_set("material_index", flags)

    def _tint(self, obj, srgb):
        """Multiply the base colour by a dye where the MR texture's R channel is 1."""
        for slot in obj.material_slots:
            tree = slot.material.node_tree
            shader = tree.nodes.get("Principled BSDF")
            mix = tree.nodes.get("dye_mix")
            if shader is None:
                continue
            if mix is None:
                mix = self._dye_nodes(tree, shader)
            colour = (1, 1, 1) if srgb is None else [((int(srgb[i:i + 2], 16) / 255 + 0.055) / 1.055) ** 2.4
                                                     for i in (1, 3, 5)]
            mix.inputs["B"].default_value = (*colour, 1)

    @staticmethod
    def _dye_nodes(tree, shader):
        base_link = shader.inputs["Base Color"].links[0]
        mr = next(node for node in tree.nodes if node.type == "TEX_IMAGE" and node.image
                  and node.image.colorspace_settings.name == "Non-Color"
                  and any(link.to_node.type == "SEPARATE_COLOR" for link in node.outputs["Color"].links))
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(mr.outputs["Color"], split.inputs["Color"])
        mix = tree.nodes.new("ShaderNodeMix")
        mix.name = "dye_mix"
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        tree.links.new(split.outputs["Red"], mix.inputs["Factor"])
        tree.links.new(base_link.from_socket, mix.inputs["A"])
        tree.links.new(mix.outputs["Result"], shader.inputs["Base Color"])
        return mix


def set_items(name):
    return [item["id"] for item in catalog.modelled() if item["wear"]["set"] == name]


def tiles_for(sheet):
    kind, _, arg = sheet.partition(":")
    ids = arg.split(",") if kind in ("pieces", "look", "dev", "close") else []
    if kind == "set":
        items = set_items(arg)
        return [(view, f"{arg} {view}", {}, 1.75, items) for view in ("front", "three_quarter", "back")], 3, (420, 600)
    if kind == "bodies":
        items = set_items(arg)
        tiles = []
        for frame in (0, 1):
            for label, height, combo in BODIES:
                weights = body_mix(**combo)
                if frame:
                    weights["body.frame+"] = 1.0
                tiles.append(("front", f"{'F' if frame else 'M'} {label}", weights, height, items))
        return tiles, 5, (240, 470)
    if kind == "pieces":
        return [(_view_for(item_id), item_id, {}, 1.75, [item_id]) for item_id in ids], min(len(ids), 6), (300, 400)
    if kind == "look":
        return [(view, view, {}, 1.75, ids) for view in ("front", "three_quarter", "back")], 3, (420, 600)
    if kind == "dev":
        return [(view, view, {}, 1.75, ids) for view in ("front", "three_quarter", "side", "back")], 4, (300, 450)
    if kind == "close":
        return [(view, view, {}, 1.75, ids) for view in ("upper34", "back_close", "lower34")], 3, (560, 620)
    if kind == "views":
        views, _, rest = arg.partition("@")
        return [(view, view, {}, 1.75, rest.split(",")) for view in views.split("+")], len(views.split("+")), (520, 520)
    raise ValueError(f"unknown sheet {sheet}")


def _view_for(item_id):
    slot = catalog.wearables()[item_id]["wear"]["slot"]
    return {"head": "head34", "amulet": "upper34", "chest": "three_quarter", "back": "three_quarter_back",
            "backpack": "back_close", "utility": "hip34", "waist": "hip34", "feet": "lower34", "legs": "lower34",
            "hands": "hand", "arms": "arm", "shoulders": "upper34"}.get(slot, "three_quarter")


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    assets, sheet, out = Path(args[0]), args[1], Path(args[2])
    wardrobe = Wardrobe(assets, args[3] if len(args) > 3 else None)
    tiles, columns, size = tiles_for(sheet)
    stage = Stage(size)
    stage.camera.data.clip_start = 0.05
    work = out.with_suffix("")
    work.mkdir(parents=True, exist_ok=True)
    paths = []
    for index, (view, label, weights, height, items) in enumerate(tiles):
        wardrobe.dress(items)
        wardrobe.shape(weights, height)
        path = work / f"{index:03d}.png"
        stage.render(view, label, path, height / 1.75 if sheet.startswith("bodies") else 1.0)
        paths.append(path)
    compose(paths, columns, out)
    print(json.dumps({"sheet": sheet, "tiles": len(paths), "out": str(out)}))


if __name__ == "__main__":
    main()
