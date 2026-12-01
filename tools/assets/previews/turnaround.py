"""Comparable evidence renders of published GLBs (SR00, SR02, SR03).

Every model gets the same studio, camera framing, light and resolution, so
renders of the baseline, the improved pilot and its variants line up. Run:

blender --background --factory-startup --python turnaround.py -- \
    <out dir> <name>=<lod.glb> [<name>=<lod.glb> ...] [--gpu] [--size 960x640] \
    [--views front,side,back,threequarter,wireframe,closeup] [--clips Walk:0,5,10,15,20,25;Attack:0,4,7,12]
    [--clip-view threequarter] [--scale 0.4] [--center 0,-0.1,0.3]

`--gpu` (OptiX) only speeds up evidence renders; factory bakes stay on CPU.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

# Camera direction (from target) and framing in meters for a 1.8 m animal; -Y is the animal's front.
VIEWS = {
    "front": ((0.0, -1.0, 0.12), 2.6),
    "side": ((1.0, 0.0, 0.05), 4.6),
    "back": ((0.0, 1.0, 0.12), 2.6),
    "threequarter": ((0.85, -0.75, 0.42), 4.2),
    "wireframe": ((0.85, -0.75, 0.42), 4.2),
    "closeup": ((0.75, -0.9, 0.25), 1.15),
    "feet": ((0.8, -0.8, 0.15), 1.1),
}


def _options(args):
    options = {"gpu": False, "size": (960, 640), "views": list(VIEWS), "clips": {}, "models": [], "clip_view": None, "scale": 1.0, "center": None}
    index = 1
    while index < len(args):
        arg = args[index]
        if arg == "--gpu":
            options["gpu"] = True
        elif arg == "--size":
            index += 1
            options["size"] = tuple(int(value) for value in args[index].split("x"))
        elif arg == "--views":
            index += 1
            options["views"] = [value for value in args[index].split(",") if value]
        elif arg == "--center":
            index += 1
            options["center"] = Vector(tuple(float(value) for value in args[index].split(",")))
        elif arg == "--scale":
            index += 1
            options["scale"] = float(args[index])
        elif arg == "--clip-view":
            index += 1
            options["clip_view"] = args[index]
        elif arg == "--clips":
            index += 1
            for item in args[index].split(";"):
                name, frames = item.split(":")
                options["clips"][name] = [int(value) for value in frames.split(",")]
        else:
            name, path = arg.split("=", 1)
            options["models"].append((name, Path(path)))
        index += 1
    return Path(args[0]), options


def _studio(scene, options):
    scene.render.engine = "CYCLES"
    if options["gpu"]:
        preferences = bpy.context.preferences.addons["cycles"].preferences
        preferences.compute_device_type = "OPTIX"
        preferences.get_devices()
        for device in preferences.devices:
            device.use = device.type == "OPTIX"
        scene.cycles.device = "GPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.render.resolution_x, scene.render.resolution_y = options["size"]
    scene.render.fps = 30
    scene.view_settings.view_transform = "AgX"
    scene.world = bpy.data.worlds.new("Studio sky")
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.46, 0.52, 0.58, 1.0)
    background.inputs["Strength"].default_value = 0.55
    bpy.ops.mesh.primitive_plane_add(size=60.0, location=(0.0, 0.0, 0.0))
    floor = bpy.context.object
    material = bpy.data.materials.new("Studio floor")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.20, 0.21, 0.20, 1.0)
    shader.inputs["Roughness"].default_value = 0.9
    floor.data.materials.append(material)
    sun = bpy.data.objects.new("Key", bpy.data.lights.new("Key", "SUN"))
    sun.data.energy = 3.2
    sun.data.angle = math.radians(3.0)
    sun.rotation_euler = (math.radians(48.0), 0.0, math.radians(38.0))
    fill = bpy.data.objects.new("Rim", bpy.data.lights.new("Rim", "SUN"))
    fill.data.energy = 0.9
    fill.rotation_euler = (math.radians(65.0), 0.0, math.radians(200.0))
    for light in (sun, fill):
        scene.collection.objects.link(light)
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.data.type = "ORTHO"
    scene.collection.objects.link(camera)
    scene.camera = camera
    return camera


def _load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    added = [obj for obj in bpy.data.objects if obj not in before]
    return added


def _wire(objects, enabled):
    """Overlay dark edges with a linked duplicate so the shaded model stays visible."""
    for obj in [obj for obj in bpy.data.objects if obj.get("evidence_wire")]:
        bpy.data.objects.remove(obj, do_unlink=True)
    if not enabled:
        return
    dark = bpy.data.materials.get("evidence wire") or bpy.data.materials.new("evidence wire")
    dark.use_nodes = True
    dark.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.01, 0.012, 0.015, 1.0)
    for obj in objects:
        if obj.type != "MESH" or not obj.visible_get():
            continue
        copy = obj.copy()
        copy["evidence_wire"] = True
        bpy.context.scene.collection.objects.link(copy)
        modifier = copy.modifiers.new("evidence_wire", "WIREFRAME")
        modifier.thickness = 0.0045
        modifier.use_even_offset = False
        modifier.use_replace = True
        for slot in copy.material_slots:
            slot.link = "OBJECT"
            slot.material = dark


def _frame(camera, direction, extent, center):
    direction = Vector(direction).normalized()
    camera.data.ortho_scale = extent
    camera.location = center + direction * 12.0
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()


def _strips(objects):
    for obj in objects:
        if obj.type == "ARMATURE" and obj.animation_data:
            return obj, {strip.action.name: strip for track in obj.animation_data.nla_tracks
                         for strip in track.strips}
    return None, {}


def _play(armature, strips, clip, frame):
    state = armature.animation_data
    for track in state.nla_tracks:
        track.mute = True
    state.action = strips[clip].action if clip else None
    if clip:
        slot = strips[clip].action_slot
        if slot is not None:
            state.action_slot = slot
    bpy.context.scene.frame_set(frame + 1)


def main():
    out, options = _options(sys.argv[sys.argv.index("--") + 1:])
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = _studio(scene, options)
    for name, path in options["models"]:
        objects = _load(path)
        armature, strips = _strips(objects)
        # `--scale` frames smaller or larger animals with the same composition.
        size = options["scale"]
        center = options["center"] or Vector((0.0, 0.55, 0.88)) * size
        for view in options["views"]:
            direction, extent = VIEWS[view]
            target = center
            if view == "closeup":
                target = Vector((0.0, -0.95, 1.50)) * size
            elif view == "feet":
                target = Vector((0.0, -0.05, 0.18)) * size
            if armature:
                _play(armature, strips, "Idle" if "Idle" in strips else None, 0)
            _wire(objects, view == "wireframe")
            _frame(camera, direction, extent * size, target)
            scene.render.filepath = str(out / f"{name}-{view}.png")
            bpy.ops.render.render(write_still=True)
            _wire(objects, False)
        for clip, frames in options["clips"].items():
            if not armature or clip not in strips:
                continue
            for frame in frames:
                _play(armature, strips, clip, frame)
                direction = VIEWS["side"][0] if clip != "Attack" else (0.9, -0.55, 0.2)
                if options["clip_view"]:
                    direction = VIEWS[options["clip_view"]][0]
                _frame(camera, direction, 4.6 * size, center)
                suffix = f"-{options['clip_view']}" if options["clip_view"] else ""
                scene.render.filepath = str(out / f"{name}-{clip.lower()}-{frame:02}{suffix}.png")
                bpy.ops.render.render(write_still=True)
        for obj in objects:
            bpy.data.objects.remove(obj, do_unlink=True)


main()
