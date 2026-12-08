"""Render an assembled kit layout (published GLBs at their region placements) with Cycles.

Shows what ships: every structure imports its published LOD GLB once and is instanced at
its layout transform (region cm, x east, z north, Bevy yaw), on a flat sand ground, so the
seams, gate halves and quadrant symmetry can be inspected together. Run inside Blender:

blender --background --factory-startup --python kit_showcase.py -- <layout.json> <assets root>
    <out dir> <views.json> [lod]

`views.json` maps a view name to {"eye": [x, y, z], "target": [x, y, z], "lens": mm,
"size": [w, h]} in local metres around the layout centre (x east, y up, z north), plus an
optional "center": [x_cm, z_cm] entry.
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def _blender(x, y, z):
    return Vector((x, -z, y))


def _import(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [obj for obj in bpy.data.objects if obj not in before]
    root = bpy.data.objects.new(f"proto {path.parent.name}", None)
    bpy.context.collection.objects.link(root)
    for obj in new:
        if obj.parent is None:
            obj.parent = root
    return root, new


def _instance(proto_objs, name, location, yaw_deg, scale):
    holder = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(holder)
    holder.location = location
    holder.rotation_euler = (0.0, 0.0, math.radians(yaw_deg))
    holder.scale = (scale, scale, scale)
    for obj, world in proto_objs:
        if obj.type != "MESH":
            continue
        copy = bpy.data.objects.new(f"{name} {obj.name}", obj.data)
        bpy.context.collection.objects.link(copy)
        copy.parent = holder
        copy.matrix_parent_inverse.identity()
        copy.matrix_basis = world
    return holder


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    layout_path, assets_root, out_dir, views_path = (Path(a) for a in args[:4])
    lod = int(args[4]) if len(args) > 4 else 0
    layout = json.loads(layout_path.read_text())
    views = json.loads(views_path.read_text())
    center = views.pop("center", [0, 0])
    out_dir.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "AgX"
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    sky = world.node_tree.nodes.new("ShaderNodeTexSky")
    sky.sky_type = "NISHITA"
    sky.sun_elevation = math.radians(32)
    sky.sun_rotation = math.radians(150)
    world.node_tree.links.new(sky.outputs["Color"], world.node_tree.nodes["Background"].inputs["Color"])
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.35
    scene.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.2
    sun.data.angle = math.radians(1.5)
    sun.rotation_euler = (math.radians(58), 0.0, math.radians(150))
    scene.collection.objects.link(sun)

    bpy.ops.mesh.primitive_plane_add(size=400, location=(0, 0, -0.02))
    ground = bpy.context.object
    mat = bpy.data.materials.new("ground")
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.42, 0.33, 0.21, 1)
    mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.95
    ground.data.materials.append(mat)

    protos = {}
    for structure in layout["structures"]:
        asset = structure["asset_id"]
        if asset not in protos:
            path = assets_root / "environment" / asset / f"lod{lod}.glb"
            if not path.exists():
                path = assets_root / "environment" / asset / "lod0.glb"
            if not path.exists():
                print("SHOWCASE missing", asset)
                protos[asset] = None
                continue
            root, objs = _import(path)
            bpy.context.view_layer.update()
            protos[asset] = [(obj, obj.matrix_world.copy()) for obj in objs]
            for obj in objs:
                obj.hide_render = True
                obj.hide_set(True)
        if protos[asset] is None:
            continue
        x = (structure["x_cm"] - center[0]) / 100
        z = (structure["z_cm"] - center[1]) / 100
        _instance(protos[asset], structure["id"], _blender(x, 0.0, z), structure.get("yaw_deg", 0),
                  structure.get("scale_pct", 100) / 100)
    bpy.context.view_layer.update()
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    for name, view in views.items():
        eye, target = _blender(*view["eye"]), _blender(*view["target"])
        camera.location = eye
        camera.rotation_euler = (target - eye).to_track_quat("-Z", "Y").to_euler()
        camera.data.lens = view.get("lens", 28)
        camera.data.clip_end = 2000
        w, h = view.get("size", [1280, 720])
        scene.render.resolution_x, scene.render.resolution_y = w, h
        scene.render.filepath = str(out_dir / f"{name}.png")
        bpy.ops.render.render(write_still=True)
        print("SHOWCASE wrote", scene.render.filepath)


if __name__ == "__main__":
    main()
