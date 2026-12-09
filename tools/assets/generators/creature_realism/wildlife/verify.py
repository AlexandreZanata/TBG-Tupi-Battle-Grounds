"""Stage 10 deformation, ground-contact and UV audit of a published Frontier Fauna GLB (ADR-0069).

Run via Blender:
    blender --background --factory-startup --python verify.py -- <lod0.glb> <report.json>

Measures, for every clip sampled every second frame: degenerate (area < 1e-9 m^2) and NaN
triangles, the lowest point (feet must stay within 3 cm of the ground in stance clips)
and the longest edge stretch ratio against rest; jaw opening in the offensive clips; and on
the rest pose the UV collapse ratio (faces whose uv/3D area density is under 2 % of the
median) per material. Exit code 1 when any gate fails.
"""

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix

STANCE = ("Idle", "Walk", "Run", "Charge", "LookAround", "Alert", "Feed")


def _load(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    arm = next((o for o in bpy.data.objects if o.type == "ARMATURE"), None)
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    strips = {}
    if arm and arm.animation_data:
        strips = {st.action.name.split(".")[0]: st for tr in arm.animation_data.nla_tracks for st in tr.strips}
    return arm, meshes, strips


def _play(arm, strips, clip, frame):
    state = arm.animation_data
    for tr in state.nla_tracks:
        tr.mute = True
    if clip is None:
        state.action = None
        for pb in arm.pose.bones:
            pb.matrix_basis = Matrix()
    else:
        st = strips[clip]
        state.action = st.action
        if st.action_slot is not None:
            state.action_slot = st.action_slot
    bpy.context.scene.frame_set(int(frame) + 1)
    bpy.context.view_layer.update()


def _metrics(mesh_obj, rest_edges=None):
    deps = bpy.context.evaluated_depsgraph_get()
    ev = mesh_obj.evaluated_get(deps)
    mesh = ev.to_mesh()
    mat = ev.matrix_world
    pts = [mat @ v.co for v in mesh.vertices]
    degen = 0
    for poly in mesh.polygons:
        a, b, c = (pts[i] for i in poly.vertices[:3])
        area = 0.5 * (b - a).cross(c - a).length
        if not area > 1e-9:
            degen += 1
    edges = [(pts[e.vertices[0]] - pts[e.vertices[1]]).length for e in mesh.edges]
    stretch = 1.0
    if rest_edges is not None:
        stretch = max((e / r for e, r in zip(edges, rest_edges) if r > 1e-6), default=1.0)
    min_z = min(p.z for p in pts)
    ev.to_mesh_clear()
    return degen, min_z, stretch, edges


def _jaw_deg(arm):
    jaw, head = arm.pose.bones.get("jaw"), arm.pose.bones.get("head")
    rel = head.matrix.to_quaternion().inverted() @ jaw.matrix.to_quaternion()
    rest = head.bone.matrix_local.to_quaternion().inverted() @ jaw.bone.matrix_local.to_quaternion()
    return math.degrees((rest.inverted() @ rel).angle)


def _uv_collapse(mesh_obj):
    mesh = mesh_obj.data
    uv = mesh.uv_layers.active
    out = {}
    if uv is None:
        return {"missing_uv": True}
    per_mat = {}
    for poly in mesh.polygons:
        loops = list(poly.loop_indices)
        p = [mesh.vertices[mesh.loops[i].vertex_index].co for i in loops[:3]]
        u = [uv.data[i].uv for i in loops[:3]]
        a3 = 0.5 * (p[1] - p[0]).cross(p[2] - p[0]).length
        a2 = 0.5 * abs((u[1].x - u[0].x) * (u[2].y - u[0].y) - (u[2].x - u[0].x) * (u[1].y - u[0].y))
        if a3 > 1e-12:
            per_mat.setdefault(poly.material_index, []).append(a2 / a3)
    for mi, ratios in per_mat.items():
        ratios.sort()
        med = ratios[len(ratios) // 2]
        bad = sum(1 for r in ratios if r < 0.02 * med)
        out[str(mi)] = {"faces": len(ratios), "collapsed": bad, "ratio": round(bad / max(len(ratios), 1), 5)}
    return out


def audit(glb, report):
    arm, meshes, strips = _load(glb)
    body = max(meshes, key=lambda o: len(o.data.polygons))
    _play(arm, strips, None, 0)
    _, rest_min, _, rest_edges = _metrics(body)
    result = {"glb": str(glb), "triangles": sum(len(o.data.polygons) for o in meshes), "rest_min_z": round(rest_min, 4),
              "clips": {}, "uv": _uv_collapse(body)}
    failures = []
    for clip, st in sorted(strips.items()):
        start, end = st.action.frame_range
        frames = list(range(int(start), int(end) + 1, 2))
        worst_degen, low, worst_stretch, jaw = 0, 1e9, 1.0, 0.0
        for f in frames:
            _play(arm, strips, clip, f - 1)
            degen, min_z, stretch, _ = _metrics(body, rest_edges)
            worst_degen = max(worst_degen, degen)
            low = min(low, min_z)
            worst_stretch = max(worst_stretch, stretch)
            jaw = max(jaw, _jaw_deg(arm))
        result["clips"][clip] = {"frames": len(frames), "degenerate": worst_degen, "min_z": round(low, 4),
                                 "max_edge_stretch": round(worst_stretch, 3), "max_jaw_deg": round(jaw, 1)}
        if worst_degen:
            failures.append(f"{clip}: {worst_degen} degenerate triangles")
        if clip in STANCE and low < -0.03:
            failures.append(f"{clip}: sinks {low:.3f} m below the ground")
        if worst_stretch > 3.0:
            failures.append(f"{clip}: edge stretch {worst_stretch:.2f}x")
    for mi, info in result["uv"].items():
        if isinstance(info, dict) and info.get("ratio", 0.0) > 0.002:
            failures.append(f"uv material {mi}: {info['collapsed']} collapsed faces")
    result["failures"] = failures
    Path(report).write_text(json.dumps(result, indent=2), encoding="utf-8")
    print("VERIFY", "PASS" if not failures else "FAIL", json.dumps(failures))
    return not failures


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    sys.exit(0 if audit(args[0], args[1]) else 1)
