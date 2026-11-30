"""Render a published GLB from fixed views with Cycles on the CPU (ART-012-I05).

The preview imports the exported file, so it shows what ships rather than
the generator's scene. Run only by the factory CLI:
blender --background --factory-startup --python render.py -- <lod.glb> <out dir> [view]
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

# Camera offsets in Blender space, where an imported asset faces -Y.
VIEWS = {"front": (0, -1, 0), "side": (1, 0, 0), "back": (0, 1, 0), "perspective": (1, -1, 0.6)}


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    source, out_dir = map(Path, args[:2])
    selected = args[2] if len(args) == 3 else None
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 24
    scene.render.resolution_x = scene.render.resolution_y = 512
    scene.world = bpy.data.worlds.new("preview")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.72, 0.75, 0.8, 1.0)

    # The importer adds a hidden helper mesh for bone display; frame only what renders.
    meshes = [obj for obj in scene.objects if obj.type == "MESH" and obj.visible_get() and not obj.hide_render]
    corners = [obj.matrix_world @ Vector(corner) for obj in meshes for corner in obj.bound_box]
    low = Vector(min(point[axis] for point in corners) for axis in range(3))
    high = Vector(max(point[axis] for point in corners) for axis in range(3))
    center, radius = (low + high) / 2, max((high - low).length / 2, 0.1)

    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (math.radians(50), 0.0, math.radians(30))
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = radius * 2.3
    for obj in (sun, camera):
        scene.collection.objects.link(obj)
    scene.camera = camera

    def render(name, offset):
        direction = Vector(offset).normalized()
        camera.location = center + direction * radius * 4
        camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(out_dir / f"{name}.png")
        bpy.ops.render.render(write_still=True)

    for name, offset in VIEWS.items():
        if selected is None or selected == name:
            render(name, offset)
    if selected is None or selected == "wireframe":
        for obj in meshes:
            wire = obj.modifiers.new("preview_wire", "WIREFRAME")
            # Acute organic triangles exaggerate an even offset at sharp tips.
            wire.use_even_offset = False
            wire.thickness = radius * 0.005
        render("wireframe", VIEWS["perspective"])


main()
