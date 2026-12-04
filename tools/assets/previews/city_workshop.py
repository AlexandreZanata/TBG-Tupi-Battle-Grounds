"""Save the editable city architecture library from the Asset Factory's procedural sources."""

import sys
from pathlib import Path

import bpy
from mathutils import Quaternion

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
from factory import recipes
from generators import outpost_kit
from generators.explorer_city import buildings, surfaces
from generators.explorer_city.catalog import BUILDINGS, EXTRAS
from generators.outpost_kit.builder import REGIONS


def sel_groups(obj, city):
    """Select all limestone, canvas or metal components together when revising the master."""
    uv = obj.data.uv_layers.active.data
    masks = {}
    for poly in obj.data.polygons:
        pts = [uv[i].uv for i in poly.loop_indices]
        u = sum(p.x for p in pts) / len(pts)
        v = sum(p.y for p in pts) / len(pts)
        if city and v < 0.5:
            mat = surfaces.SWATCHES[min(7, int(u * 8)) + 8 * min(1, int(v * 4))][0]
        else:
            w = (v - 0.5) * 2 if city else v
            mat = next(
                (r for r, (a, b, aa, bb) in REGIONS.items() if a <= u <= aa and b <= w <= bb), "edge"
            )
        masks.setdefault(mat, set()).update(poly.vertices)
    for name, indices in sorted(masks.items()):
        group = obj.vertex_groups.new(name=name.title())
        group.add(list(indices), 1.0, "REPLACE")


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    heritage = ["outpost_vault_a", "outpost_lodge_a", "outpost_stable_a"]
    ids = heritage + [f"city_{k}_a" for k in BUILDINGS + EXTRAS]
    for i, asset in enumerate(ids):
        recipe = recipes.load(asset)
        city = recipe["template"] == "env_explorer_city_v1"
        previous = set(bpy.data.objects)
        if city:
            buildings.build(recipe)
        else:
            kind = recipe["template"].removeprefix("env_").removesuffix("_v1")
            outpost_kit.builder(kind)(recipe)
        objects = set(bpy.data.objects) - previous
        collection = bpy.data.collections.new(asset)
        scene.collection.children.link(collection)
        collection.asset_mark()
        collection.asset_data.description = (
            asset.replace("_", " ").title() + " | metric, full detail, packed PBR maps."
        )
        root = next(o for o in objects if o.parent is None)
        for obj in objects:
            for old in list(obj.users_collection):
                old.objects.unlink(obj)
            collection.objects.link(obj)
            if obj.type == "MESH":
                sel_groups(obj, city)
        root.name = asset + " | origin"
        root.location = ((i % 5 - 2) * 9.9, (i // 5 - 1.5) * 9.1, 0)
        # A dragged asset collection lands at its original local game pivot.
        collection.instance_offset = root.location
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            space = area.spaces.active
            space.region_3d.view_distance = 55
            space.region_3d.view_rotation = Quaternion((0.81, 0.48, -0.17, -0.28)).normalized()
            space.region_3d.view_location = (0, 0, 1)
            space.shading.color_type = "TEXTURE"
            space.overlay.show_floor = False
    dst = Path(sys.argv[sys.argv.index("--") + 1])
    dst.parent.mkdir(parents=True, exist_ok=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(dst), compress=True)


if __name__ == "__main__":
    main()
