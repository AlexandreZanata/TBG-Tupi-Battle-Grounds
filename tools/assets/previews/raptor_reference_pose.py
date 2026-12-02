"""Create a posed reference-review copy of the rigged Raptor Blender asset."""

import argparse
from math import radians
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import _aim_camera, _render, _setup_neutral_studio  # noqa: E402


# Keep the extended tail in frame with the same world-space scale for both assets.
PROFILE_FRAME = ((0.0, 0.54, 0.90), (1.0, 0.0, 0.045), 4.85)
REFERENCE_PITCH = {"neck_01": 12, "neck_02": 5, "head": -16}


def apply_named_pose(armature, scene):
    animation = armature.animation_data_create()
    animation.action = None
    for track in animation.nla_tracks:
        track.mute = True
    for bone in armature.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)

    action = bpy.data.actions.new("Reference Profile Pose")
    action.use_fake_user = True
    animation.action = action
    sagittal_axis = Vector((1, 0, 0))
    for name, pitch in REFERENCE_PITCH.items():
        bone = armature.pose.bones[name]
        local_axis = bone.bone.matrix_local.to_3x3().inverted() @ sagittal_axis
        bone.rotation_mode = "QUATERNION"
        bone.rotation_quaternion = Quaternion(local_axis, radians(pitch))
        bone.keyframe_insert("rotation_quaternion", frame=1, group=name)
    scene.frame_set(1)


def open_on_preview_camera():
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                view = area.spaces.active
                view.region_3d.view_perspective = "CAMERA"
                view.overlay.show_overlays = False
                view.shading.type = "MATERIAL"
                view.shading.use_scene_world = True
                view.shading.use_scene_lights = True


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game_ready", type=Path)
    parser.add_argument("review_blend", type=Path)
    parser.add_argument("profile_png", type=Path)
    parser.add_argument("--samples", type=int, default=16)
    args = parser.parse_args(argv)

    source = args.game_ready.resolve()
    output = args.review_blend.resolve()
    if source == output:
        parser.error("Save the review copy to a separate Blender file.")

    bpy.ops.wm.open_mainfile(filepath=str(source))
    scene = bpy.context.scene
    scene.name = "Reference Profile Review"
    rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    apply_named_pose(rig, scene)

    camera = _setup_neutral_studio(scene, samples=args.samples, res=(960, 640))
    camera.name = "Raptor Reference Profile Camera"
    bpy.data.objects["CR_Studio_Floor"].scale *= 4.0
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 4
    target, direction, width = PROFILE_FRAME
    _aim_camera(camera, target, direction, 15.0, ortho_scale=width)
    open_on_preview_camera()

    png = args.profile_png.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(png)
    bpy.ops.wm.save_as_mainfile(filepath=str(output), compress=True)
    bpy.ops.wm.open_mainfile(filepath=str(output))
    _render(bpy.context.scene, png)


if __name__ == "__main__":
    main()
