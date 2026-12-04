"""Evidence renders of a mount with its saddle and rider, composed by sockets (AF07, ART-007).

The saddle's root sits on the mount's `socket_saddle`; the rider is placed so
its rest-pose `socket_seat` coincides with the mount's `socket_rider`
(ART-007-I07), so the renders show exactly what the client composes. Run:

blender --background --factory-startup --python mounted.py -- <out dir> \
    --mount <lod.glb> [--saddle <lod.glb>] [--armor <lod.glb>] [--rider <lod.glb>] \
    [--gpu] [--size 960x640] \
    --shots name:MountClip@frame:RiderClip@frame:view[;...]

A clip may be `-` for the rest pose, a mount clip `hide` hides the mount and
saddle, and a rider clip `ground+Clip` stands the rider on the ground beside
the mount playing an on-foot clip. Views: left, right, front, threequarter,
back, top, close; and for a standing rider: human, human_side, face.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

VIEWS = {
    "left": ((1.0, 0.0, 0.12), 3.6),
    "right": ((-1.0, 0.0, 0.12), 3.6),
    "front": ((0.0, -1.0, 0.15), 3.0),
    "back": ((0.0, 1.0, 0.2), 3.0),
    "threequarter": ((0.9, -0.8, 0.45), 3.6),
    "top": ((0.35, -0.2, 1.0), 2.6),
    "close": ((0.9, -0.55, 0.35), 1.7),
    "human": ((0.35, -1.0, 0.12), 2.3),
    "human_side": ((1.0, 0.0, 0.10), 2.3),
    "face": ((0.35, -1.0, 0.05), 0.42),
}
CENTER = Vector((0.15, 0.15, 1.15))
STANDING = Vector((0.85, -0.16, 0.0))
TARGETS = {"close": Vector((0.0, -0.05, 1.45)), "human": STANDING + Vector((0.0, 0.0, 0.92)),
           "human_side": STANDING + Vector((0.0, 0.0, 0.92)), "face": STANDING + Vector((0.0, -0.06, 1.64))}


def _options(args):
    options = {
        "gpu": False,
        "size": (960, 640),
        "mount": None,
        "saddle": None,
        "armor": None,
        "rider": None,
        "weapon": None,
        "shots": [],
    }
    index = 1
    while index < len(args):
        arg = args[index]
        if arg == "--gpu":
            options["gpu"] = True
        elif arg in ("--mount", "--saddle", "--armor", "--rider", "--weapon"):
            index += 1
            options[arg[2:]] = Path(args[index])
        elif arg == "--size":
            index += 1
            options["size"] = tuple(int(value) for value in args[index].split("x"))
        elif arg == "--shots":
            index += 1
            options["shots"] = [shot.split(":") for shot in args[index].split(";") if shot]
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
    scene.view_settings.view_transform = "AgX"
    scene.world = bpy.data.worlds.new("Studio sky")
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.46, 0.52, 0.58, 1.0)
    background.inputs["Strength"].default_value = 0.55
    bpy.ops.mesh.primitive_plane_add(size=60.0, location=(0.0, 0.0, 0.0))
    material = bpy.data.materials.new("Studio floor")
    material.use_nodes = True
    material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.20, 0.21, 0.20, 1.0)
    bpy.context.object.data.materials.append(material)
    for name, energy, pitch, yaw in (("Key", 3.2, 48.0, 38.0), ("Rim", 0.9, 65.0, 200.0)):
        light = bpy.data.objects.new(name, bpy.data.lights.new(name, "SUN"))
        light.data.energy = energy
        light.rotation_euler = (math.radians(pitch), 0.0, math.radians(yaw))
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
    # The glTF importer also creates a parentless bone-display icosphere. Its vertices are not asset geometry.
    root = max((obj for obj in added if obj.parent is None), key=lambda obj: len(obj.children_recursive))
    added = [root, *root.children_recursive]
    armature = next((obj for obj in added if obj.type == "ARMATURE"), None)
    strips = {}
    if armature and armature.animation_data:
        # Two models may both have an Idle; the importer renames the second action Idle.001.
        strips = {strip.action.name.split(".")[0]: strip for track in armature.animation_data.nla_tracks
                  for strip in track.strips}
    sockets = {obj.name.split(".")[0]: obj for obj in added if obj.name.startswith("socket_")}
    return {"root": root, "armature": armature, "strips": strips, "sockets": sockets, "objects": added}


def _play(model, clip, frame):
    armature = model["armature"]
    if armature is None or armature.animation_data is None:
        return
    state = armature.animation_data
    for track in state.nla_tracks:
        track.mute = True
    strip = model["strips"].get(clip)
    state.action = strip.action if strip else None
    if strip is not None and strip.action_slot is not None:
        state.action_slot = strip.action_slot
    if strip is None:
        for bone in armature.pose.bones:
            bone.matrix_basis = Matrix()
    bpy.context.scene.frame_set(int(frame) + 1)


def _seat_offset(rider):
    """The rider root's transform that puts its rest `socket_seat` at the origin."""
    armature = rider["armature"]
    armature.data.pose_position = "REST"
    bpy.context.view_layer.update()
    seat = rider["root"].matrix_world.inverted() @ rider["sockets"]["socket_seat"].matrix_world
    armature.data.pose_position = "POSE"
    return seat.inverted()


def _frame(camera, view):
    direction, extent = VIEWS[view]
    direction = Vector(direction).normalized()
    camera.data.ortho_scale = extent
    target = TARGETS.get(view, CENTER)
    camera.location = target + direction * 12.0
    camera.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()


def main():
    out, options = _options(sys.argv[sys.argv.index("--") + 1:])
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    camera = _studio(scene, options)
    mount = _load(options["mount"])
    saddle = None
    if options["saddle"]:
        saddle = _load(options["saddle"])
        saddle["root"].parent = mount["sockets"]["socket_saddle"]
        saddle["root"].matrix_parent_inverse = Matrix()
        saddle["root"].matrix_basis = Matrix()
    # ECO05: body armor rides the same socket, as the client attaches it.
    if options["armor"]:
        armor = _load(options["armor"])
        armor["root"].parent = mount["sockets"]["socket_saddle"]
        armor["root"].matrix_parent_inverse = Matrix()
        armor["root"].matrix_basis = Matrix()
    rider, seated = None, Matrix()
    if options["rider"]:
        rider = _load(options["rider"])
        seated = _seat_offset(rider)
        if options["weapon"] and "socket_weapon_right" in rider["sockets"]:
            weapon = _load(options["weapon"])
            weapon["root"].parent = rider["sockets"]["socket_weapon_right"]
            weapon["root"].matrix_parent_inverse = Matrix()
            weapon["root"].matrix_basis = Matrix()
    for name, mount_clip, mount_frame, rider_clip, rider_frame, view in (
            (shot[0], *shot[1].split("@"), *shot[2].split("@"), shot[3]) for shot in options["shots"]):
        hidden = mount_clip == "hide"
        # Only the mount's and saddle's own objects: a seated rider is parented below them.
        for model in (mount, saddle):
            for obj in (model["objects"] if model else []):
                obj.hide_render = hidden
        _play(mount, "-" if hidden else mount_clip, mount_frame)
        if rider:
            root = rider["root"]
            if rider_clip.startswith("ground"):
                root.parent = None
                root.matrix_world = Matrix.Translation(STANDING)
                _play(rider, rider_clip.split("+")[1] if "+" in rider_clip else "Idle", rider_frame)
            else:
                root.parent = mount["sockets"]["socket_rider"]
                root.matrix_parent_inverse = Matrix()
                root.matrix_basis = seated
                _play(rider, rider_clip, rider_frame)
        _frame(camera, view)
        scene.render.filepath = str(out / f"{name}.png")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
