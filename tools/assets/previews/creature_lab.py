"""Creature Lab evidence renders (Expansion 01): sheet, animation strip,
scale lineup, LOD comparison and lighting variants for experimental GLBs.

Run headless:
  blender --background --factory-startup --python creature_lab.py -- sheet <lod0.glb> <out dir>
  blender --background --factory-startup --python creature_lab.py -- animstrip <lod0.glb> <out dir>
  blender --background --factory-startup --python creature_lab.py -- scale <lab lod0.glb> <out dir>
  blender --background --factory-startup --python creature_lab.py -- lods <creature dir> <out dir>
  blender --background --factory-startup --python creature_lab.py -- lighting <lod0.glb> <out dir>

Cycles CPU, imported GLBs only (what would ship), like previews/render.py.
An imported asset faces -Y in Blender space.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

SAMPLES = 16
RES = 512


def bounds_of(objects):
    meshes = [o for o in objects if o.type == "MESH" and o.visible_get() and not o.hide_render]
    corners = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    low = Vector(min(p[a] for p in corners) for a in range(3))
    high = Vector(max(p[a] for p in corners) for a in range(3))
    return low, high


def setup(samples=SAMPLES, res=RES):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x = scene.render.resolution_y = res
    scene.world = bpy.data.worlds.new("lab")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.72, 0.75, 0.8, 1.0)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.7
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (math.radians(50), 0.0, math.radians(30))
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(sun)
    scene.collection.objects.link(camera)
    scene.camera = camera
    return scene, sun, camera


def import_glb(path):
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    return [o for o in bpy.context.scene.objects if o not in before]


def frame(camera, center, direction, radius, out):
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = radius * 2.15
    direction = Vector(direction).normalized()
    camera.location = center + direction * radius * 4
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.render.filepath = str(out)
    bpy.ops.render.render(write_still=True)


def frame_perspective(camera, center, direction, distance, out):
    camera.data.type = "PERSP"
    camera.data.lens = 50
    direction = Vector(direction).normalized()
    camera.location = center + direction * distance
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.render.filepath = str(out)
    bpy.ops.render.render(write_still=True)


def sheet(glb, out_dir):
    scene, sun, camera = setup()
    out_dir.mkdir(parents=True, exist_ok=True)
    objects = import_glb(glb)
    low, high = bounds_of(objects)
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)
    for name, direction in (("front", (0, -1, 0)), ("side", (1, 0, 0)),
                            ("back", (0, 1, 0)), ("perspective", (1, -1, 0.6))):
        frame(camera, center, direction, radius, out_dir / f"{name}.png")
    # Head close-up: the snout end (-Y) and the top of the bounds.
    head = Vector((center.x, low.y + (high.y - low.y) * 0.10, high.z - (high.z - low.z) * 0.22))
    frame_perspective(camera, head, (0.8, -1.0, 0.45), radius * 0.85, out_dir / "head_closeup.png")
    meshes = [o for o in objects if o.type == "MESH"]
    for obj in meshes:
        wire = obj.modifiers.new("lab_wire", "WIREFRAME")
        wire.use_even_offset = False
        wire.thickness = radius * 0.005
    frame(camera, center, (1, -1, 0.6), radius, out_dir / "wireframe.png")


def animstrip(glb, out_dir):
    scene, sun, camera = setup(res=384)
    out_dir.mkdir(parents=True, exist_ok=True)
    objects = import_glb(glb)
    armature = next((o for o in objects if o.type == "ARMATURE"), None)
    low, high = bounds_of(objects)
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)
    picks = [("Idle", 0.1), ("Walk", 0.3), ("Run", 0.3), ("Rest", 0.5), ("Feed", 0.35)]
    for extra in ("Attack", "HeavyBite", "TailSweep", "Alert", "Death"):
        if extra in bpy.data.actions:
            picks.append((extra, 0.55 if extra != "Death" else 0.95))
    if armature is None or not armature.animation_data:
        print("animstrip: no armature/actions in", glb)
        return
    for clip, share in picks:
        action = bpy.data.actions.get(clip)
        if action is None:
            continue
        armature.animation_data.action = action
        first, last = action.frame_range
        scene.frame_set(int(first + (last - first) * share))
        bpy.context.view_layer.update()
        frame(camera, center, (1, -0.35, 0.25), radius, out_dir / f"anim_{clip}.png")


def _grounded_shift(objects):
    low, _high = bounds_of(objects)
    for obj in objects:
        if obj.parent is None:
            obj.location.z -= low.z


def scale_lineup(lab_glb, out_dir):
    """Human (left), production forest raptor (middle), lab species (right)."""
    scene, sun, camera = setup()
    out_dir.mkdir(parents=True, exist_ok=True)
    repo = Path(__file__).resolve().parents[3]
    lineup = [repo / "assets/characters/human_base/lod0.glb",
              repo / "assets/creatures/raptor_forest/lod0.glb",
              Path(lab_glb)]
    # Line up nose-to-tail along Y so the side camera sees all three profiles.
    cursor = 0.0
    all_objects = []
    for path in lineup:
        objects = import_glb(path)
        _grounded_shift(objects)
        low, high = bounds_of(objects)
        length = high.y - low.y
        shift = cursor - low.y
        for obj in objects:
            if obj.parent is None:
                obj.location.y += shift
        cursor += length + 0.35
        all_objects += objects
        print(f"scale: {path.name} length {length:.2f} m")
    bpy.context.view_layer.update()
    low, high = bounds_of(all_objects)
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)
    frame(camera, center, (1, 0, 0.12), radius, out_dir / "scale_lineup_side.png")
    frame(camera, center, (1, -0.35, 0.4), radius, out_dir / "scale_lineup_perspective.png")


def lods(creature_dir, out_dir):
    scene, sun, camera = setup()
    out_dir.mkdir(parents=True, exist_ok=True)
    cursor, all_objects = 0.0, []
    for lod in range(3):
        path = Path(creature_dir) / f"lod{lod}.glb"
        if not path.is_file():
            continue
        objects = import_glb(path)
        _grounded_shift(objects)
        low, high = bounds_of(objects)
        for obj in objects:
            if obj.parent is None:
                obj.location.y += cursor - low.y
        cursor += (high.y - low.y) + 0.35
        all_objects += objects
    bpy.context.view_layer.update()
    low, high = bounds_of(all_objects)
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)
    frame(camera, center, (1, 0, 0.3), radius, out_dir / "lods_side_by_side.png")


def lighting(glb, out_dir):
    scene, sun, camera = setup()
    out_dir.mkdir(parents=True, exist_ok=True)
    objects = import_glb(glb)
    low, high = bounds_of(objects)
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)
    variants = [
        ("noon", (1.0, 0.98, 0.94), 3.2, (35, 0, 20), 0.7),
        ("golden", (1.0, 0.82, 0.58), 2.6, (72, 0, -35), 0.45),
        ("overcast", (0.85, 0.9, 1.0), 1.1, (18, 0, 80), 1.5),
    ]
    for name, color, energy, rotation, strength in variants:
        sun.data.color = color
        sun.data.energy = energy
        sun.rotation_euler = tuple(math.radians(a) for a in rotation)
        scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = strength
        frame(camera, center, (1, -1, 0.6), radius, out_dir / f"light_{name}.png")


MODES = {"sheet": sheet, "animstrip": animstrip, "scale": scale_lineup,
         "lods": lods, "lighting": lighting}


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    mode, source, out_dir = args[0], Path(args[1]), Path(args[2])
    MODES[mode](source, out_dir)
    print(f"creature_lab preview {mode} done -> {out_dir}")


main()
