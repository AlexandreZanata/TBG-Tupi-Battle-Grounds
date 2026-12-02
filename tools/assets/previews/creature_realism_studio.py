"""Neutral-studio Cycles renderer for CREATURE-REALISM audits, clay passes and evidence (CR00-CR10).

Keeps lighting, camera framing, AgX color management and world scale strictly
identical across baseline and refined candidates so before/after comparisons
cannot be masked by dramatic shadows or grading tricks.

Run via Blender:
    blender --background --factory-startup --python creature_realism_studio.py -- \
        --mode <baseline-all|clay|evidence> --out <dir> [options]
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


REPO_ROOT = Path(__file__).resolve().parents[3]
ASSETS = REPO_ROOT / "assets"
DEFAULT_RES = (1024, 768)
CLAY_COLOR = (0.36, 0.37, 0.38, 1.0)


def _enable_cycles(scene, samples=64, res=DEFAULT_RES):
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 3
    scene.render.resolution_x, scene.render.resolution_y = res
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    try:
        scene.view_settings.look = "AgX - Medium Contrast"
    except TypeError:
        pass
    scene.view_settings.exposure = 0.0
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        gpu_found = False
        for device in prefs.devices:
            if device.type == "OPTIX":
                device.use = True
                gpu_found = True
            else:
                device.use = False
        scene.cycles.device = "GPU" if gpu_found else "CPU"
    except Exception:
        scene.cycles.device = "CPU"


def _setup_neutral_studio(scene, samples=64, res=DEFAULT_RES):
    """Flat, even, anatomy-revealing neutral studio (no harsh cinematic shadows)."""
    _enable_cycles(scene, samples=samples, res=res)
    scene.world = bpy.data.worlds.new("CR_Neutral_World")
    scene.world.use_nodes = True
    bg = scene.world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.38, 0.40, 0.43, 1.0)
    bg.inputs["Strength"].default_value = 0.72

    # Matte neutral studio floor.
    bpy.ops.mesh.primitive_plane_add(size=80.0, location=(0.0, 0.0, 0.0))
    floor = bpy.context.object
    floor.name = "CR_Studio_Floor"
    floor_mat = bpy.data.materials.new("CR_Floor_Mat")
    floor_mat.use_nodes = True
    bsdf = floor_mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (0.24, 0.25, 0.26, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.88
    floor.data.materials.append(floor_mat)

    # Balanced soft neutral 3-point area studio rig (reveals silhouettes and planes clearly).
    lights = (
        ("CR_Key", (3.6, -4.2, 4.4), (0.0, 0.0, 1.0), 480.0, 3.2, (1.0, 0.985, 0.96)),
        ("CR_Fill", (-4.4, -2.8, 3.0), (0.0, 0.0, 1.0), 260.0, 4.2, (0.94, 0.97, 1.0)),
        ("CR_BackRim", (-1.8, 4.6, 3.6), (0.0, 0.0, 1.0), 210.0, 3.0, (0.98, 0.99, 1.0)),
        ("CR_UnderBounce", (0.0, -2.5, 0.55), (0.0, 0.0, 1.0), 55.0, 3.5, (0.96, 0.96, 0.98)),
    )
    for name, loc, target, energy, size, color in lights:
        data = bpy.data.lights.new(name, type="AREA")
        data.energy = energy
        data.size = size
        data.color = color
        obj = bpy.data.objects.new(name, data)
        obj.location = Vector(loc)
        direction = Vector(target) - obj.location
        obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(obj)

    cam_data = bpy.data.cameras.new("CR_Camera")
    cam_data.lens = 55.0
    cam_data.clip_start = 0.02
    cam_data.clip_end = 200.0
    cam = bpy.data.objects.new("CR_Camera", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    return cam


def _load_glb(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    added = [obj for obj in bpy.data.objects if obj not in before]
    root = max((obj for obj in added if obj.parent is None), key=lambda obj: len(obj.children_recursive))
    added = [root, *root.children_recursive]
    armature = next((obj for obj in added if obj.type == "ARMATURE"), None)
    meshes = [obj for obj in added if obj.type == "MESH"]
    strips = {}
    if armature and armature.animation_data:
        strips = {
            strip.action.name.split(".")[0]: strip
            for track in armature.animation_data.nla_tracks
            for strip in track.strips
        }
    sockets = {obj.name.split(".")[0]: obj for obj in added if obj.name.startswith("socket_")}
    return {
        "root": root,
        "armature": armature,
        "meshes": meshes,
        "strips": strips,
        "sockets": sockets,
        "objects": added,
    }


def _play(model, clip, frame):
    armature = model["armature"]
    if armature is None or armature.animation_data is None:
        return
    state = armature.animation_data
    for track in state.nla_tracks:
        track.mute = True
    if clip in (None, "-", "Rest"):
        state.action = None
        for bone in armature.pose.bones:
            bone.matrix_basis = Matrix()
        bpy.context.scene.frame_set(1)
        bpy.context.view_layer.update()
        return
    strip = model["strips"].get(clip)
    state.action = strip.action if strip else None
    if strip is not None and strip.action_slot is not None:
        state.action_slot = strip.action_slot
    bpy.context.scene.frame_set(int(frame) + 1)
    bpy.context.view_layer.update()


def _world_bounds(meshes):
    deps = bpy.context.evaluated_depsgraph_get()
    lo = Vector((math.inf, math.inf, math.inf))
    hi = Vector((-math.inf, -math.inf, -math.inf))
    for obj in meshes:
        ev = obj.evaluated_get(deps)
        mesh = ev.to_mesh()
        mat = ev.matrix_world
        for v in mesh.vertices:
            p = mat @ v.co
            lo.x, lo.y, lo.z = min(lo.x, p.x), min(lo.y, p.y), min(lo.z, p.z)
            hi.x, hi.y, hi.z = max(hi.x, p.x), max(hi.y, p.y), max(hi.z, p.z)
        ev.to_mesh_clear()
    return lo, hi


def _aim_camera(cam, target, direction, distance, lens=55.0, ortho_scale=None):
    cam.data.type = "ORTHO" if ortho_scale is not None else "PERSP"
    if ortho_scale is not None:
        cam.data.ortho_scale = ortho_scale
    else:
        cam.data.lens = lens
    d = Vector(direction).normalized()
    tgt = Vector(target)
    cam.location = tgt + d * distance
    cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()


def _render(scene, filepath):
    filepath = Path(filepath)
    filepath.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(filepath)
    bpy.ops.render.render(write_still=True)


def _apply_clay_material(meshes):
    mat = bpy.data.materials.new("CR_Neutral_Clay")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = CLAY_COLOR
    bsdf.inputs["Roughness"].default_value = 0.56
    bsdf.inputs["Specular IOR Level"].default_value = 0.35
    for obj in meshes:
        obj.data.materials.clear()
        obj.data.materials.append(mat)


def _apply_wireframe_material(meshes):
    """Clean neutral shaded base with crisp dark wireframe overlay via Cycles Wireframe node."""
    mat = bpy.data.materials.new("CR_Wireframe_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    wire = nt.nodes.new("ShaderNodeWireframe")
    wire.use_pixel_size = True
    wire.inputs["Size"].default_value = 1.15
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.inputs[6].default_value = (0.56, 0.58, 0.60, 1.0)
    mix.inputs[7].default_value = (0.04, 0.05, 0.07, 1.0)
    nt.links.new(wire.outputs["Fac"], mix.inputs[0])
    nt.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.62
    for obj in meshes:
        obj.data.materials.clear()
        obj.data.materials.append(mat)


def _seat_offset(rider):
    armature = rider["armature"]
    armature.data.pose_position = "REST"
    bpy.context.view_layer.update()
    seat = rider["root"].matrix_world.inverted() @ rider["sockets"]["socket_seat"].matrix_world
    armature.data.pose_position = "POSE"
    return seat.inverted()


def _bone_world_head(model, bone_name):
    arm = model["armature"]
    if arm is None or bone_name not in arm.pose.bones:
        return None
    return arm.matrix_world @ arm.pose.bones[bone_name].head


def _bone_world_tail(model, bone_name):
    arm = model["armature"]
    if arm is None or bone_name not in arm.pose.bones:
        return None
    return arm.matrix_world @ arm.pose.bones[bone_name].tail


def _raptor_anchors(meshes, model=None):
    """Anatomical camera targets for a ~1.80 m raptor facing -Y, +Z up.

    Uses actual evaluated mesh AABB (ignoring tiny glTF bone-shape helpers) so
    skull, eye, mouth and foot closeups always center accurately even when glTF
    import resets leaf bone lengths.
    """
    real_meshes = [m for m in meshes if len(m.data.polygons) > 100] or meshes
    lo, hi = _world_bounds(real_meshes)
    center = (lo + hi) * 0.5
    body_center = Vector((0.0, center.y, hi.z * 0.50))
    # Exact skull/eye/mouth positions relative to snout tip (`lo.y`) and crown (`hi.z`)!
    head = Vector((0.0, lo.y + 0.30, hi.z - 0.175))
    eye = Vector((0.068, lo.y + 0.412, hi.z - 0.082))
    mouth = Vector((0.0, lo.y + 0.25, hi.z - 0.24))
    feet = Vector((0.0, 0.20, 0.095))
    flank = Vector((0.18, 0.02, hi.z * 0.62))
    if model and model.get("armature"):
        # During posed Attack, track the posed `head` bone origin delta cleanly!
        arm = model["armature"]
        if "head" in arm.pose.bones:
            pb = arm.pose.bones["head"]
            head_now = arm.matrix_world @ pb.head
            head_rest = arm.matrix_world @ pb.bone.head_local
            delta = head_now - head_rest
            if delta.length > 0.02:
                # Forward-offset along posed head orientation so Attack mouth closeup stays centered!
                q = (arm.matrix_world.to_quaternion() @ pb.matrix.to_quaternion())
                q_rest = (arm.matrix_world.to_quaternion() @ pb.bone.matrix_local.to_quaternion())
                dq = q @ q_rest.inverted()
                mouth_local = Vector((0.0, -1.08, 1.54)) - head_rest
                mouth = head_now + dq @ mouth_local
    return {
        "lo": lo, "hi": hi, "center": center, "body": body_center,
        "head": head, "eye": eye, "mouth": mouth, "feet": feet, "flank": flank,
    }


def _render_generic_baseline(glb_path, out_dir, name, samples=48):
    """Render 4 neutral baseline plates for any existing creature family."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    cam = _setup_neutral_studio(scene, samples=samples, res=(960, 720))
    model = _load_glb(glb_path)
    _play(model, "Rest", 0)
    lo, hi = _world_bounds(model["meshes"])
    size = hi - lo
    center = (lo + hi) * 0.5
    span = max(size.x, size.y, size.z)

    # Hero 3/4 view (front-left)
    _aim_camera(cam, center, (0.85, -0.90, 0.34), span * 1.32, lens=52.0)
    _render(scene, out_dir / f"{name}_threequarter.png")

    # Side profile (left side facing left)
    _aim_camera(cam, center, (1.0, 0.0, 0.08), span * 1.48, lens=65.0)
    _render(scene, out_dir / f"{name}_side.png")

    # Game-camera top-down angled view
    _aim_camera(cam, center, (0.42, -0.65, 1.05), span * 1.45, lens=50.0)
    _render(scene, out_dir / f"{name}_gamecam.png")

    # Head / front-3/4 closeup
    head_tgt = Vector((0.0, lo.y + size.y * 0.14, lo.z + size.z * 0.72))
    bh = _bone_world_head(model, "head")
    bt = _bone_world_tail(model, "head")
    if bh is not None and bt is not None:
        head_tgt = bh.lerp(bt, 0.45)
    head_dist = max(0.72, size.z * 0.72)
    _aim_camera(cam, head_tgt, (0.72, -0.82, 0.16), head_dist, lens=75.0)
    _render(scene, out_dir / f"{name}_head.png")


def _render_raptor_suite(glb_path, out_dir, prefix, samples=64, include_wire=True, include_mounted=True):
    """Render standardized raptor camera views (identical for baseline and candidate)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    cam = _setup_neutral_studio(scene, samples=samples, res=DEFAULT_RES)
    model = _load_glb(glb_path)
    _play(model, "Rest", 0)
    a = _raptor_anchors(model["meshes"], model)
    lo, hi = a["lo"], a["hi"]
    span = max((hi - lo).x, (hi - lo).y, (hi - lo).z)

    # 1. Front
    _aim_camera(cam, Vector((0.0, lo.y + 0.55, hi.z * 0.52)), (0.0, -1.0, 0.08), 4.25, lens=55.0)
    _render(scene, out_dir / f"{prefix}_01_front.png")

    # 2. Side profile (full snout-to-tail framing!)
    _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.5, hi.z * 0.49)), (1.0, 0.0, 0.03), span * 1.92, lens=58.0)
    _render(scene, out_dir / f"{prefix}_02_side.png")

    # 3. Rear
    _aim_camera(cam, Vector((0.0, hi.y * 0.30, hi.z * 0.48)), (0.0, 1.0, 0.16), 4.2, lens=55.0)
    _render(scene, out_dir / f"{prefix}_03_rear.png")

    # 4. Three-quarter perspective (full snout-to-tail hero!)
    _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.48)), (0.86, -0.88, 0.28), span * 1.54, lens=52.0)
    _render(scene, out_dir / f"{prefix}_04_threequarter.png")

    # 5. Game-camera top-down
    _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.42)), (0.38, -0.58, 1.02), span * 1.48, lens=48.0)
    _render(scene, out_dir / f"{prefix}_05_gamecam_top.png")

    # 6. Skull closeup (full head 3/4 side from nostril tip to occiput)
    _aim_camera(cam, a["head"], (0.85, -0.52, 0.10), 1.06, lens=78.0)
    _render(scene, out_dir / f"{prefix}_06_skull_close.png")

    # 7. Eye closeup (dead-center on golden slit-pupil eye & sculpted eyelids!)
    _aim_camera(cam, a["eye"], (0.90, -0.42, 0.04), 0.36, lens=95.0)
    _render(scene, out_dir / f"{prefix}_07_eye_close.png")

    # 8. Open mouth closeup (Attack frame 5: jaw wide open ~40 deg)
    _play(model, "Attack", 5)
    a_atk = _raptor_anchors(model["meshes"], model)
    _aim_camera(cam, a_atk["mouth"], (0.80, -0.58, 0.02), 0.84, lens=80.0)
    _render(scene, out_dir / f"{prefix}_08_mouth_open_close.png")

    # 9. Feet & claws closeup (Rest pose)
    _play(model, "Rest", 0)
    _aim_camera(cam, a["feet"], (0.84, -0.58, 0.24), 0.96, lens=72.0)
    _render(scene, out_dir / f"{prefix}_09_feet_claws_close.png")

    # 10. Skin & scales closeup (flank / shoulder / neck transition)
    _aim_camera(cam, a["flank"], (0.94, -0.28, 0.14), 1.05, lens=78.0)
    _render(scene, out_dir / f"{prefix}_10_skin_scales_close.png")

    # 14. Walk pose (mid-stride frame 7)
    _play(model, "Walk", 7)
    _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.48)), (0.90, -0.78, 0.24), span * 1.54, lens=52.0)
    _render(scene, out_dir / f"{prefix}_14_pose_walk.png")

    # 15. Attack pose (lunge/bite frame 5)
    _play(model, "Attack", 5)
    _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.36, hi.z * 0.48)), (0.86, -0.82, 0.24), span * 1.54, lens=52.0)
    _render(scene, out_dir / f"{prefix}_15_pose_attack.png")

    # 12. Wireframe of final mesh (Rest pose)
    if include_wire:
        _play(model, "Rest", 0)
        _apply_wireframe_material(model["meshes"])
        _aim_camera(cam, Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.48)), (0.88, -0.88, 0.28), span * 1.54, lens=52.0)
        _render(scene, out_dir / f"{prefix}_12_wireframe_full.png")
        _aim_camera(cam, a["head"], (0.85, -0.52, 0.10), 0.92, lens=80.0)
        _render(scene, out_dir / f"{prefix}_12b_wireframe_head.png")

    # 16. Mounted validation (raptor_saddle + human_base + besta_tupi)
    if include_mounted:
        _render_mounted_suite(glb_path, out_dir, prefix, samples=samples)


def _render_mounted_suite(glb_path, out_dir, prefix, samples=64):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    cam = _setup_neutral_studio(scene, samples=samples, res=DEFAULT_RES)
    mount = _load_glb(glb_path)
    saddle = _load_glb(ASSETS / "equipment/raptor_saddle/lod0.glb")
    rider = _load_glb(ASSETS / "characters/human_base/lod0.glb")
    weapon = _load_glb(ASSETS / "equipment/besta_tupi/lod0.glb")

    saddle["root"].parent = mount["sockets"]["socket_saddle"]
    saddle["root"].matrix_parent_inverse = Matrix()
    saddle["root"].matrix_basis = Matrix()

    seated = _seat_offset(rider)
    rider["root"].parent = mount["sockets"]["socket_rider"]
    rider["root"].matrix_parent_inverse = Matrix()
    rider["root"].matrix_basis = seated

    weapon["root"].parent = rider["sockets"]["socket_weapon_right"]
    weapon["root"].matrix_parent_inverse = Matrix()
    weapon["root"].matrix_basis = Matrix()

    # 16a. Mounted RideIdle hero 3/4
    _play(mount, "Idle", 0)
    _play(rider, "RideIdle", 0)
    _aim_camera(cam, Vector((0.0, 0.12, 1.28)), (0.88, -0.84, 0.32), 4.75, lens=55.0)
    _render(scene, out_dir / f"{prefix}_16_mounted_ride_idle.png")

    # 16b. Mounted saddle-contact & stirrup close-up (verify zero thigh/saddle clipping!)
    _aim_camera(cam, Vector((0.0, -0.05, 1.38)), (0.94, -0.45, 0.24), 2.15, lens=65.0)
    _render(scene, out_dir / f"{prefix}_16b_mounted_saddle_close.png")

    # 16c. Mounted RideRun mid-stride
    _play(mount, "Run", 5)
    _play(rider, "RideRun", 5)
    _aim_camera(cam, Vector((0.0, 0.12, 1.28)), (0.92, -0.74, 0.28), 4.75, lens=55.0)
    _render(scene, out_dir / f"{prefix}_16c_mounted_ride_run.png")

    # 16d. Mounted RideAim with weapon
    _play(mount, "Idle", 12)
    _play(rider, "RideAim", 4)
    _aim_camera(cam, Vector((0.0, 0.04, 1.34)), (0.76, -0.92, 0.28), 4.55, lens=55.0)
    _render(scene, out_dir / f"{prefix}_16d_mounted_ride_aim.png")


def _render_clay_blend(blend_path, out_dir, prefix="clay", samples=56):
    """Render neutral matte gray clay views from a high-poly .blend sculpt."""
    bpy.ops.wm.open_mainfile(filepath=str(blend_path))
    scene = bpy.context.scene
    # Remove any cameras/lights/floors saved in the sculpt file before setting neutral studio.
    for obj in list(bpy.data.objects):
        if obj.type in ("CAMERA", "LIGHT") or obj.name.startswith("CR_"):
            bpy.data.objects.remove(obj, do_unlink=True)
    cam = _setup_neutral_studio(scene, samples=samples, res=DEFAULT_RES)
    meshes = [obj for obj in bpy.data.objects if obj.type == "MESH" and not obj.name.startswith("CR_") and not obj.hide_render]
    _apply_clay_material(meshes)
    bpy.context.view_layer.update()

    lo, hi = _world_bounds(meshes)
    span = max((hi - lo).x, (hi - lo).y, (hi - lo).z)
    head_t = Vector((0.0, lo.y + 0.31, hi.z - 0.16))
    eye_t = Vector((0.068, lo.y + 0.40, hi.z - 0.088))
    mouth_t = Vector((0.0, lo.y + 0.23, hi.z - 0.22))
    feet_t = Vector((0.0, 0.19, 0.11))

    shots = (
        ("01_front", Vector((0.0, lo.y + 0.55, hi.z * 0.52)), (0.0, -1.0, 0.08), 4.25, 55.0),
        ("02_side", Vector((0.0, (lo.y + hi.y) * 0.5, hi.z * 0.49)), (1.0, 0.0, 0.03), span * 1.92, 58.0),
        ("03_rear", Vector((0.0, hi.y * 0.30, hi.z * 0.48)), (0.0, 1.0, 0.16), 4.2, 55.0),
        ("04_threequarter", Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.48)), (0.86, -0.88, 0.28), span * 1.54, 52.0),
        ("05_gamecam_top", Vector((0.0, (lo.y + hi.y) * 0.46, hi.z * 0.42)), (0.38, -0.58, 1.02), span * 1.48, 48.0),
        ("06_skull_close", head_t, (0.85, -0.52, 0.10), 0.96, 80.0),
        ("07_eye_close", eye_t, (0.90, -0.40, 0.06), 0.46, 95.0),
        ("08_mouth_close", mouth_t, (0.80, -0.58, 0.02), 0.78, 80.0),
        ("09_feet_close", feet_t, (0.84, -0.58, 0.24), 0.96, 72.0),
    )
    for tag, tgt, direction, dist, lens in shots:
        _aim_camera(cam, tgt, direction, dist, lens=lens)
        _render(scene, out_dir / f"{prefix}_{tag}.png")


def _render_side_by_side(before_glb, after_glb, out_dir, prefix, samples=64):
    """Render BEFORE (left) and AFTER (right) in ONE neutral studio frame (identical light/cam/scale)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    cam = _setup_neutral_studio(scene, samples=samples, res=(1440, 810))
    before = _load_glb(before_glb)
    after = _load_glb(after_glb)
    _play(before, "Rest", 0)
    _play(after, "Rest", 0)

    # Full-body 3/4 before/after: place perpendicular to camera ray so BOTH have identical scale!
    # View dir = (0.52, -0.85, 0.25) -> horizontal right vector = (0.85, 0.52, 0.0)
    before["root"].location = Vector((-1.06, -0.65, 0.0))
    after["root"].location = Vector((1.06, 0.65, 0.0))
    bpy.context.view_layer.update()
    _aim_camera(cam, Vector((0.0, 0.25, 0.90)), (0.52, -0.85, 0.25), 6.85, lens=54.0)
    _render(scene, out_dir / f"{prefix}_13_compare_before_after_body.png")

    # Side-by-side head closeup: perpendicular to camera ray -> BOTH full heads identically framed!
    # View dir = (0.48, -0.88, 0.08) -> horizontal right vector = (0.88, 0.48, 0.0)
    before["root"].location = Vector((-0.37, -0.20, 0.0))
    after["root"].location = Vector((0.37, 0.20, 0.0))
    bpy.context.view_layer.update()
    a_after = _raptor_anchors(after["meshes"], after)
    head_mid = Vector((0.0, a_after["head"].y - 0.20, a_after["head"].z))
    _aim_camera(cam, head_mid, (0.48, -0.88, 0.08), 2.38, lens=62.0)
    _render(scene, out_dir / f"{prefix}_13b_compare_before_after_head.png")

    # Side-by-side game-camera top view: BOTH entire raptors framed snout-to-tail!
    # View dir = (0.28, -0.62, 1.04) -> horizontal right vector ≈ (0.91, 0.41, 0.0)
    before["root"].location = Vector((-1.05, -0.47, 0.0))
    after["root"].location = Vector((1.05, 0.47, 0.0))
    bpy.context.view_layer.update()
    _aim_camera(cam, Vector((0.0, 0.45, 0.80)), (0.28, -0.62, 1.04), 7.65, lens=46.0)
    _render(scene, out_dir / f"{prefix}_13c_compare_before_after_gamecam.png")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    parser = argparse.ArgumentParser()
    parser.add_argument("--mode", required=True, choices=("baseline-all", "clay", "evidence"))
    parser.add_argument("--out", required=True)
    parser.add_argument("--blend", default=None)
    parser.add_argument("--candidate", default=None)
    parser.add_argument("--baseline", default=str(ASSETS / "creatures/raptor_forest/lod0.glb"))
    parser.add_argument("--prefix", default="raptor_cr")
    parser.add_argument("--samples", type=int, default=64)
    args = parser.parse_args(argv)
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    if args.mode == "baseline-all":
        families = (
            ("raptor_forest", ASSETS / "creatures/raptor_forest/lod0.glb"),
            ("carnotaurus_crimson", ASSETS / "creatures/carnotaurus_crimson/lod0.glb"),
            ("ankylosaurus_moss", ASSETS / "creatures/ankylosaurus_moss/lod0.glb"),
            ("capybara", ASSETS / "creatures/capybara/lod0.glb"),
            ("toxodon", ASSETS / "creatures/toxodon/lod0.glb"),
            ("terror_bird", ASSETS / "creatures/terror_bird/lod0.glb"),
        )
        for name, path in families:
            _render_generic_baseline(path, out / "families", name, samples=min(48, args.samples))
        _render_raptor_suite(ASSETS / "creatures/raptor_forest/lod0.glb", out / "raptor_baseline",
                             "baseline", samples=args.samples, include_wire=True, include_mounted=True)
    elif args.mode == "clay":
        _render_clay_blend(Path(args.blend), out, prefix=args.prefix, samples=args.samples)
    elif args.mode == "evidence":
        _render_raptor_suite(Path(args.candidate), out, args.prefix, samples=args.samples,
                             include_wire=True, include_mounted=True)
        if args.blend:
            _render_clay_blend(Path(args.blend), out / "highpoly_clay", prefix=f"{args.prefix}_11_highpoly",
                               samples=args.samples)
        _render_side_by_side(Path(args.baseline), Path(args.candidate), out, args.prefix, samples=args.samples)


if __name__ == "__main__":
    main()
