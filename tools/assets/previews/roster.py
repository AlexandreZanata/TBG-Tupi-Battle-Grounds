"""Render a portrait and two eight-angle turntables from a published player and saddle rig."""

import math
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _seat_offset, _studio


def capture(scene, camera, target, direction, span, path):
    camera.data.ortho_scale = span
    camera.location = Vector(target) + direction * 11
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def main():
    human, out, prefix = sys.argv[sys.argv.index("--")+1:]
    out = Path(out)
    repository = Path(__file__).resolve().parents[3] / "assets"
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = _studio(scene, {"size": (224, 256), "gpu": False})
    scene.render.film_transparent = True
    scene.cycles.samples = 10
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.file_format = "PNG"
    for obj in scene.objects:
        if obj.type == "MESH":
            obj.hide_render = True
    rider = _load(Path(human))
    offset = _seat_offset(rider)
    _play(rider, "Idle", 0)
    capture(scene,camera,(0,0,1.48),Vector((0.45,-1,0.15)).normalized(),0.69,out / f"{prefix}_portrait.png")
    for pose in ("foot","mounted"):
        if pose == "mounted":
            dino = _load(repository / "creatures/raptor_forest/lod0.glb")
            saddle = _load(repository / "equipment/raptor_saddle/lod0.glb")
            saddle["root"].parent = dino["sockets"]["socket_saddle"]
            saddle["root"].matrix_parent_inverse = Matrix()
            saddle["root"].matrix_basis = Matrix()
            rider["root"].parent = dino["sockets"]["socket_rider"]
            rider["root"].matrix_parent_inverse = Matrix()
            rider["root"].matrix_basis = offset
            _play(dino, "Idle", 1)
            _play(rider, "RideIdle", 1)
        for i in range(8):
            yaw = math.radians(26 + 45 * i)
            direction = Vector((math.sin(yaw),-math.cos(yaw),0.18)).normalized()
            capture(scene,camera,(0,0,1.05 if pose=="mounted" else 0.91), direction,
                    4.25 if pose=="mounted" else 2.03,out / f"{prefix}_{pose}_{i}.png")


if __name__ == "__main__":
    main()
