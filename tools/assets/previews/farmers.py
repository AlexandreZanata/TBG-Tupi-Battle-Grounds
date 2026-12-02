"""Render the three shipped farm workers together in a CPU studio from their LOD0 files."""
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _studio


def spot(scene, name, position, target, power, tint, size):
    light = bpy.data.lights.new(name, "AREA")
    light.energy, light.color, light.shape, light.size = power, tint, "DISK", size
    obj = bpy.data.objects.new(name, light)
    scene.collection.objects.link(obj)
    obj.location = position
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def main():
    out = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
    out.parent.mkdir(exist_ok=True, parents=True)
    assets = Path(__file__).resolve().parents[3] / "assets" / "characters"
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = _studio(scene, {"size": (1728, 944), "gpu": False})
    scene.cycles.samples = 24
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 4
    floor = bpy.data.materials["Studio floor"]
    floor.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.050,.066,.065,1)
    for light in bpy.data.lights:
        if light.type == "SUN":
            light.energy *= 0.23
            light.angle = math.radians(14)
    spot(scene, "Warm window", (-3.1,-4.3,4.0),(0,0,1),500,(1,.82,.58),3.5)
    spot(scene, "Canvas reflector", (2.5,-3.0,2.4),(0,0,.95),260,(.85,.91,1),3.2)
    spot(scene, "Hair light", (1.7,2.6,3.6),(0,0,1),680,(1,.77,.46),2.2)
    for asset, x, depth, turn in [
        ("farmer_grower",-1.05,0.02,17),
        ("farmer_storekeeper",0,-.08,-10),
        ("farmer_carter",1.04,.08,-24),
    ]:
        worker = _load(assets / asset / "lod0.glb")
        _play(worker, "Idle", 1)
        stage = bpy.data.objects.new(asset + " mark", None)
        scene.collection.objects.link(stage)
        worker["root"].parent = stage
        stage.location = (x, depth, 0)
        stage.rotation_euler.z = math.radians(turn)
    target = Vector((0,0,.91))
    camera.location = (0.07,-7.6,1.42)
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z","Y").to_euler()
    camera.data.ortho_scale = 3.92
    scene.render.filepath = str(out)
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
