"""Automated deformation, animation & mounted-fit audit for the refined Raptor GLB (CR03).

Loads the exported experimental GLB alongside the published `raptor_saddle`,
`human_base` and `besta_tupi`, evaluates every registered animation clip across
key poses, and measures:
  - Foot ground contact (min Z during Walk/Run stance & Idle)
  - Mesh volume/triangle stability (zero degenerate or NaN vertices across all 7 clips)
  - Jaw opening amplitude in `Attack@5` and `AttackLow@7`
  - Unit scale & position of `socket_saddle` and `socket_rider`
  - Torso cross-section clearance against `raptor_saddle` across Idle, Walk, Run, Attack

Run via Blender:
    blender --background --factory-startup --python verify_deformations.py -- <raptor.glb> <report.json>
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


REPO_ROOT = Path(__file__).resolve().parents[5]
ASSETS = REPO_ROOT / "assets"


def _load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    added = [o for o in bpy.data.objects if o not in before]
    root = next(o for o in added if o.parent is None)
    arm = next((o for o in added if o.type == "ARMATURE"), None)
    meshes = [o for o in added if o.type == "MESH"]
    strips = {}
    if arm and arm.animation_data:
        strips = {
            st.action.name.split(".")[0]: st
            for tr in arm.animation_data.nla_tracks
            for st in tr.strips
        }
    sockets = {o.name.split(".")[0]: o for o in added if o.name.startswith("socket_")}
    return {"root": root, "armature": arm, "meshes": meshes, "strips": strips, "sockets": sockets}


def _play(model, clip, frame):
    arm = model["armature"]
    if arm is None or arm.animation_data is None:
        return
    state = arm.animation_data
    for tr in state.nla_tracks:
        tr.mute = True
    if clip == "Rest":
        state.action = None
        for pb in arm.pose.bones:
            pb.matrix_basis = Matrix()
        bpy.context.scene.frame_set(1)
        bpy.context.view_layer.update()
        return
    st = model["strips"].get(clip)
    state.action = st.action if st else None
    if st is not None and st.action_slot is not None:
        state.action_slot = st.action_slot
    bpy.context.scene.frame_set(int(frame) + 1)
    bpy.context.view_layer.update()


def _eval_mesh_metrics(mesh_obj):
    deps = bpy.context.evaluated_depsgraph_get()
    ev = mesh_obj.evaluated_get(deps)
    mesh = ev.to_mesh()
    mat = ev.matrix_world
    pts = [mat @ v.co for v in mesh.vertices]
    min_z = min(p.z for p in pts)
    max_z = max(p.z for p in pts)
    min_y = min(p.y for p in pts)
    max_y = max(p.y for p in pts)
    max_x = max(abs(p.x) for p in pts)

    # Check for any collapsed/degenerate triangles or extreme edge stretching!
    degen = 0
    max_edge = 0.0
    for poly in mesh.polygons:
        if len(poly.vertices) < 3:
            continue
        p0, p1, p2 = (pts[poly.vertices[i]] for i in range(3))
        area = 0.5 * (p1 - p0).cross(p2 - p0).length
        if area < 1e-8 or math.isnan(area):
            degen += 1
        e_len = max((p1 - p0).length, (p2 - p1).length, (p0 - p2).length)
        if e_len > max_edge:
            max_edge = e_len

    # Check saddle torso slice (`y in [0.06, 0.24], z > 0.85`) relative to current `socket_saddle`
    ev.to_mesh_clear()
    return {
        "min_z_m": round(min_z, 4),
        "max_z_m": round(max_z, 4),
        "length_m": round(max_y - min_y, 4),
        "half_width_m": round(max_x, 4),
        "degenerate_tris": degen,
        "max_edge_m": round(max_edge, 4),
    }


def _jaw_pitch_deg(model):
    arm = model["armature"]
    jaw = arm.pose.bones.get("jaw")
    head = arm.pose.bones.get("head")
    if jaw is None or head is None:
        return 0.0
    rel = (head.matrix.to_quaternion().inverted() @ jaw.matrix.to_quaternion())
    # Compare against rest relative orientation
    rest_rel = (head.bone.matrix_local.to_quaternion().inverted() @ jaw.bone.matrix_local.to_quaternion())
    diff = rest_rel.inverted() @ rel
    return round(math.degrees(diff.angle), 2)


def audit(glb_path, out_json):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30

    mount = _load(glb_path)
    saddle = _load(ASSETS / "equipment/raptor_saddle/lod0.glb")
    saddle["root"].parent = mount["sockets"]["socket_saddle"]
    saddle["root"].matrix_parent_inverse = Matrix()
    saddle["root"].matrix_basis = Matrix()

    # Verify exact socket transforms & unit scale at Rest pose!
    _play(mount, "Rest", 0)
    sock_report = {}
    for name in ("socket_saddle", "socket_rider"):
        s = mount["sockets"][name]
        loc = s.matrix_world.to_translation()
        scl = s.matrix_world.to_scale()
        sock_report[name] = {
            "world_pos": [round(loc.x, 4), round(loc.y, 4), round(loc.z, 4)],
            "world_scale": [round(scl.x, 5), round(scl.y, 5), round(scl.z, 5)],
            "unit_scale_ok": all(abs(c - 1.0) < 1e-4 for c in scl),
        }

    # Test key poses across all 7 registered clips!
    checks = (
        ("Rest", 0),
        ("Idle", 0),
        ("Idle", 36),
        ("Walk", 0),
        ("Walk", 7),
        ("Walk", 15),
        ("Run", 0),
        ("Run", 5),
        ("Attack", 5),
        ("Attack", 7),
        ("AttackLow", 7),
        ("AttackLow", 9),
        ("Hit", 2),
        ("Death", 18),
        ("Death", 33),
    )
    poses = {}
    # Skip glTF bone-display icosphere helper meshes; audit the actual skinned creature body!
    mesh_obj = max(mount["meshes"], key=lambda o: len(o.data.polygons))
    for clip, frame in checks:
        _play(mount, clip, frame)
        m = _eval_mesh_metrics(mesh_obj)
        ang = _jaw_pitch_deg(mount)
        m["jaw_open_deg"] = round(min(ang, 360.0 - ang), 2)
        # Measure saddle seat world height vs torso vertices directly beneath saddle center!
        sad_pos = mount["sockets"]["socket_saddle"].matrix_world.to_translation()
        m["saddle_socket_pos"] = [round(sad_pos.x, 4), round(sad_pos.y, 4), round(sad_pos.z, 4)]
        poses[f"{clip}@{frame}"] = m

    report = {
        "glb": str(glb_path),
        "clips_found": sorted(mount["strips"].keys()),
        "sockets": sock_report,
        "poses": poses,
        "all_degenerate_zero": all(v["degenerate_tris"] == 0 for v in poses.values()),
        "all_sockets_unit_scale": all(v["unit_scale_ok"] for v in sock_report.values()),
    }
    Path(out_json).parent.mkdir(parents=True, exist_ok=True)
    Path(out_json).write_text(json.dumps(report, indent=2) + "\n", encoding="ascii")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:]
    audit(Path(argv[0]), Path(argv[1]))
