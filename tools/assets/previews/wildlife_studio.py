"""Neutral-studio Cycles evidence for the Frontier Fauna Library (ADR-0069).

Run via Blender:
    blender --background --factory-startup --python wildlife_studio.py -- \
        --mode <clay|evidence> --out <dir> --prefix <id> (--blend <sculpt.blend> | --glb <lod0.glb>)

`clay` renders the high-poly sculpt in matte clay (silhouette, anatomy, head, feet);
`evidence` renders the published LOD0 in 16 views: textured turnaround and close-ups,
wireframe and clay topology, clip key poses (walk, run, attack contact, death), and the
LOD1/LOD2 silhouettes when they sit next to the LOD0 file. Lights, floor and camera
distances scale with the subject so a 2 m ceratopsian and a 6 m mammoth read alike.
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import (_aim_camera, _apply_clay_material, _apply_wireframe_material,  # noqa: E402
                                     _enable_cycles, _load_glb, _play, _render, _world_bounds)

RES = (900, 680)


def _studio(scene, span, samples):
    _enable_cycles(scene, samples=samples, res=RES)
    scene.world = bpy.data.worlds.new("FF_World")
    scene.world.use_nodes = True
    bg = scene.world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.40, 0.42, 0.45, 1.0)
    bg.inputs["Strength"].default_value = 0.70
    bpy.ops.mesh.primitive_plane_add(size=span * 40.0, location=(0.0, 0.0, 0.0))
    floor = bpy.context.object
    floor.name = "FF_Floor"
    mat = bpy.data.materials.new("FF_Floor")
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.25, 0.26, 0.27, 1.0)
    mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
    floor.data.materials.append(mat)
    k = span / 2.2
    for name, loc, energy, size in (("FF_Key", (3.6, -4.2, 4.4), 480.0, 3.2), ("FF_Fill", (-4.4, -2.8, 3.0), 260.0, 4.2),
                                    ("FF_Rim", (-1.8, 4.6, 3.6), 210.0, 3.0), ("FF_Under", (0.0, -2.5, 0.55), 55.0, 3.5)):
        data = bpy.data.lights.new(name, type="AREA")
        data.energy = energy * k * k
        data.size = size * k
        obj = bpy.data.objects.new(name, data)
        obj.location = Vector(loc) * k
        obj.rotation_euler = (Vector((0.0, 0.0, 0.6 * k)) - obj.location).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(obj)
    cam_data = bpy.data.cameras.new("FF_Camera")
    cam_data.clip_start = 0.01
    cam_data.clip_end = span * 60.0
    cam = bpy.data.objects.new("FF_Camera", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    return cam


def _head_target(model, lo, hi):
    arm = model.get("armature") if model else None
    if arm is not None and "head" in arm.pose.bones:
        pb = arm.pose.bones["head"]
        return arm.matrix_world @ ((pb.head + pb.tail) * 0.5), (pb.tail - pb.head).length
    return Vector((0.0, lo.y + 0.12 * (hi.y - lo.y), hi.z * 0.7)), 0.2 * (hi.y - lo.y)


def clay(blend, out, prefix, samples):
    bpy.ops.wm.open_mainfile(filepath=str(blend))
    meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.hide_render]
    lo, hi = _world_bounds(meshes)
    span = max(hi - lo)
    cam = _studio(bpy.context.scene, span, samples)
    _apply_clay_material(meshes)
    mid = (lo + hi) * 0.5
    head = Vector((0.0, lo.y + 0.10 * (hi.y - lo.y), lo.z + 0.70 * (hi.z - lo.z)))
    shots = (("01_side", mid, (1.0, 0.0, 0.05), span * 1.9, 55.0), ("02_threequarter", mid, (0.9, -0.85, 0.3), span * 1.6, 50.0),
             ("03_front", mid, (0.0, -1.0, 0.12), span * 1.5, 55.0), ("04_rear", mid, (-0.3, 1.0, 0.25), span * 1.6, 55.0),
             ("05_top", mid, (0.35, -0.5, 1.0), span * 1.6, 50.0), ("06_head", head, (0.85, -0.6, 0.15), span * 0.55, 70.0),
             ("07_feet", Vector((mid.x, mid.y, (hi.z - lo.z) * 0.15)), (0.85, -0.6, 0.25), span * 0.8, 60.0))
    for tag, tgt, d, dist, lens in shots:
        _aim_camera(cam, tgt, d, dist, lens=lens)
        _render(bpy.context.scene, out / f"{prefix}_clay_{tag}.png")


def evidence(glb, out, prefix, samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    model = _load_glb(glb)
    _play(model, "Rest", 0)
    lo, hi = _world_bounds(model["meshes"])
    span = max(hi - lo)
    scene = bpy.context.scene
    cam = _studio(scene, span, samples)
    mid = (lo + hi) * 0.5
    head, hlen = _head_target(model, lo, hi)
    feet = Vector((abs(mid.x) + (hi.x - lo.x) * 0.25, mid.y, (hi.z - lo.z) * 0.12))
    textured = (("01_side", mid, (1.0, 0.0, 0.05), span * 1.9, 55.0), ("02_threequarter", mid, (0.9, -0.85, 0.3), span * 1.6, 50.0),
                ("03_front", mid, (0.0, -1.0, 0.12), span * 1.5, 55.0), ("04_rear", mid, (-0.3, 1.0, 0.25), span * 1.6, 55.0),
                ("05_gamecam", mid, (0.4, -0.6, 1.0), span * 1.7, 48.0),
                ("06_head", head, (0.85, -0.55, 0.15), hlen * 3.0, 70.0),
                ("07_eye", head, (1.0, -0.25, 0.10), hlen * 1.6, 85.0),
                ("08_mouth", head - Vector((0.0, 0.0, hlen * 0.15)), (0.7, -0.7, -0.05), hlen * 2.2, 75.0),
                ("09_feet", feet, (0.85, -0.6, 0.25), span * 0.55, 60.0))
    for tag, tgt, d, dist, lens in textured:
        _aim_camera(cam, tgt, d, dist, lens=lens)
        _render(scene, out / f"{prefix}_{tag}.png")
    for tag, clip, frac in (("12_walk", "Walk", 0.25), ("13_run", "Run", 0.4), ("14_attack", "Attack", None),
                            ("15_death", "Death", 1.0)):
        strip = model["strips"].get(clip)
        if strip is None:
            continue
        end = strip.action.frame_range[1]
        frame = int(end * frac) if frac is not None else int(min(end, 9))
        _play(model, clip, frame)
        _aim_camera(cam, mid, (0.9, -0.85, 0.25), span * 1.6, lens=50.0)
        _render(scene, out / f"{prefix}_{tag}.png")
    _play(model, "Rest", 0)
    _apply_wireframe_material(model["meshes"])
    _aim_camera(cam, head, (0.85, -0.55, 0.15), hlen * 3.0, lens=70.0)
    _render(scene, out / f"{prefix}_10_wire_head.png")
    _aim_camera(cam, mid, (1.0, 0.0, 0.05), span * 1.9, lens=55.0)
    _render(scene, out / f"{prefix}_11_wire_side.png")
    for lod in (1, 2):
        path = Path(glb).with_name(f"lod{lod}.glb")
        if not path.exists():
            continue
        for obj in model["objects"]:
            obj.hide_render = True
        lower = _load_glb(path)
        _play(lower, "Rest", 0)
        _aim_camera(cam, mid, (0.9, -0.85, 0.3), span * 1.6, lens=50.0)
        _render(scene, out / f"{prefix}_16_lod{lod}.png")
        for obj in lower["objects"]:
            obj.hide_render = True


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--mode", required=True, choices=("clay", "evidence"))
    p.add_argument("--out", required=True)
    p.add_argument("--prefix", required=True)
    p.add_argument("--blend")
    p.add_argument("--glb")
    p.add_argument("--samples", type=int, default=48)
    a = p.parse_args(argv)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    if a.mode == "clay":
        clay(Path(a.blend), out, a.prefix, a.samples)
    else:
        evidence(Path(a.glb), out, a.prefix, a.samples)


if __name__ == "__main__":
    main()
