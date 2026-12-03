"""Render matched CPU turnarounds, anatomical details and socket-composed riding studies from a shipped GLB."""

from math import cos, pi, sin
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mounted import _load, _play, _seat_offset, _studio


def studio(scene):
    camera = _studio(scene, {"size": (576, 576), "gpu": False})
    scene.cycles.samples = 16
    floor = bpy.data.objects["Plane"]
    surface = floor.active_material
    surface.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.052, 0.061, 0.067, 1)
    # A sweep provides the same uninterrupted neutral background from every viewing angle.
    bpy.data.objects.remove(floor, do_unlink=True)
    mesh = bpy.data.meshes.new("Circular studio sweep")
    levels = [(0.01, -0.004), (3, -0.004)]
    levels += [(3 + 2 * sin(pi * i / 16), 2 - 2 * cos(pi * i / 16) - 0.004) for i in range(1, 9)] + [
        (5, 12)
    ]
    count = 80
    vertices = [
        (r * cos(2 * pi * i / count), r * sin(2 * pi * i / count), z)
        for r, z in levels
        for i in range(count)
    ]
    faces = [
        (j * count + i, (j + 1) * count + i, (j + 1) * count + (i + 1) % count, j * count + (i + 1) % count)
        for j in range(len(levels) - 1)
        for i in range(count)
    ]
    mesh.from_pydata(vertices, [], faces)
    cyclorama = bpy.data.objects.new("Cyclorama", mesh)
    scene.collection.objects.link(cyclorama)
    mesh.materials.append(surface)
    for face in mesh.polygons:
        face.use_smooth = True
    for name in ("Key", "Rim"):
        bpy.data.objects.remove(bpy.data.objects[name], do_unlink=True)
    for name, pos, watts, diameter, color in (
        ("Softbox", (-2.2, -3.0, 3.5), 420, 2.2, (1, 0.92, 0.81)),
        ("Fill", (2.7, -2.3, 2), 240, 2.0, (0.76, 0.85, 1)),
        ("Edge", (0.8, 1.6, 3.4), 440, 1.5, (1, 0.84, 0.65)),
    ):
        light = bpy.data.lights.new(name, "AREA")
        light.energy, light.shape, light.size, light.color = watts, "DISK", diameter, color
        obj = bpy.data.objects.new(name, light)
        scene.collection.objects.link(obj)
        obj.location = pos
        obj.rotation_euler = (Vector((0, 0, 1.1)) - obj.location).to_track_quat("-Z", "Y").to_euler()
    return camera


def render_file(source, output, mode):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    camera = studio(scene)
    assets = Path(__file__).resolve().parents[3] / "assets"
    model = _load(source)
    offset = _seat_offset(model)
    bones = model["armature"].pose.bones

    def shot(name, center, view, size):
        direction = Vector(view).normalized()
        camera.location = Vector(center) + direction * 3.5
        camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        camera.data.ortho_scale = size
        scene.render.filepath = str(output / (name + ".png"))
        bpy.ops.render.render(write_still=True)

    def bone(name, t=0.5):
        b = bones[name]
        return model["armature"].matrix_world @ b.head.lerp(b.tail, t)

    _play(model, "Idle", 3)
    if mode == "face-angles":
        center = (0, -0.01, 1.635)
        for name, direction in (("front", (0, -1, 0.025)), ("profile", (1, 0, 0.025)),
                                ("three-quarter", (0.72, -1, 0.025))):
            shot(name, center, direction, 0.295)
        eyes = [obj.data.shape_keys for obj in model["objects"] if obj.type == "MESH" and obj.data.shape_keys]
        if eyes:
            for keys in eyes:
                for name in ("BlinkLeft", "BlinkRight"):
                    if block := keys.key_blocks.get(name):
                        block.value = 1.0
            shot("blink", center, (0, -1, 0.025), 0.295)
        return
    shot("front", (0, 0, 0.90), (0, -1, 0.06), 1.99)
    shot("three-quarter", (0, 0, 0.90), (0.54, -1, 0.11), 1.99)
    shot("face", (0, -0.025, 1.628), (0.32, -1, 0.055), 0.315)
    if mode == "portrait":
        return
    shot("side", (0, 0, 0.90), (1, 0, 0.06), 1.99)
    shot("rear", (0, 0, 0.90), (0.13, 1, 0.1), 1.99)
    shot("clothing", (0, -0.04, 1.17), (0.32, -1, 0.08), 0.76)
    _play(model, "-", 0)
    shot("hand", bone("hand_l", 0.83), (0.6, -1, 0.67), 0.25)
    for obj in model["objects"]:
        if obj.type == "MESH" and obj.vertex_groups:
            w = obj.modifiers.new("Topology inspection", "WIREFRAME")
            w.use_replace = False
            w.use_even_offset = False
            w.thickness = 0.0007
            wire = bpy.data.materials.new("Edge ink")
            wire.diffuse_color = (0.014, 0.019, 0.012, 1)
            obj.data.materials.append(wire)
            w.material_offset = len(obj.data.materials) - 1
    shot("wireframe", (0, -0.01, 1.19), (0.32, -1, 0.08), 1.24)
    for obj in model["objects"]:
        if obj.modifiers.get("Topology inspection"):
            obj.modifiers.remove(obj.modifiers["Topology inspection"])
    for pose, frame in (("Walk", 7), ("Run", 5)):
        _play(model, pose, frame)
        shot(pose.lower(), (0, 0, 0.89), (0.55, -1, 0.12), 2.05)
    weapon = _load(assets / "equipment/besta_tupi/lod0.glb")
    weapon["root"].parent = model["sockets"]["socket_weapon_right"]
    weapon["root"].matrix_parent_inverse = Matrix()
    weapon["root"].matrix_basis = Matrix()
    for pose, frame in (("Aim", 2), ("Shoot", 3), ("Reload", 9)):
        _play(model, pose, frame)
        shot(pose.lower(), (0, -0.07, 1.17), (-0.66, -1, 0.26), 1.37)
    dino = _load(assets / "creatures/raptor_forest/lod0.glb")
    saddle = _load(assets / "equipment/raptor_saddle/lod0.glb")
    saddle["root"].parent = dino["sockets"]["socket_saddle"]
    saddle["root"].matrix_parent_inverse = Matrix()
    saddle["root"].matrix_basis = Matrix()
    model["root"].parent = dino["sockets"]["socket_rider"]
    model["root"].matrix_parent_inverse = Matrix()
    model["root"].matrix_basis = offset
    _play(dino, "Idle", 3)
    _play(model, "RideIdle", 3)
    shot("mounted", (0, 0, 1.36), (0.95, -0.64, 0.24), 3.75)


if __name__ == "__main__":
    src, out, *opts = sys.argv[sys.argv.index("--") + 1 :]
    output = Path(out).resolve()
    output.mkdir(parents=True, exist_ok=True)
    render_file(Path(src).resolve(), output, opts[0] if opts else "full")
