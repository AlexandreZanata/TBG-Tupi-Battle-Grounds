"""Measure titan mount envelopes and stirrup reach at 30 Hz on production GLBs.

Pass an asset root and output JSON after Blender's separator. This measures the
authored mount and rider rigs. Runtime IK and terrain compensation run in Bevy.
"""

import json
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from creature_realism_studio import _load_glb, _play, _seat_offset


RIDING = {
    "Idle": "RideIdle", "Breathe": "RideIdle", "Walk": "RideWalk",
    "FastWalk": "RideRun", "Run": "RideRun", "Charge": "RideRun",
    "TurnLeft": "RideIdle", "TurnRight": "RideIdle",
}
SCANNED_MOUNTS = ("tyrannosaurus", "brontosaurus")


def attach(model, socket, offset=None):
    model["root"].parent = socket
    model["root"].matrix_parent_inverse = Matrix()
    model["root"].matrix_basis = offset if offset is not None else Matrix()


def bounds(model, depsgraph):
    minima = []
    maxima = []
    for obj in model["meshes"]:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        try:
            coords = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
            mesh.vertices.foreach_get("co", coords)
            matrix = np.array(evaluated.matrix_world, dtype=np.float32)
            world = coords.reshape(-1, 3) @ matrix[:3, :3].T + matrix[:3, 3]
            minima.append(world.min(axis=0))
            maxima.append(world.max(axis=0))
        finally:
            evaluated.to_mesh_clear()
    return np.min(minima, axis=0), np.max(maxima, axis=0)


def point_world(armature, bone, use_rest=False):
    if use_rest:
        return armature.matrix_world @ armature.data.bones[bone].head_local
    return armature.matrix_world @ armature.pose.bones[bone].head


def leg_reach(rider, saddle, side, socket):
    arm = rider["armature"]
    hip = point_world(arm, f"thigh_{side}")
    tread = saddle["sockets"][f"socket_stirrup_{socket}"]
    ankle_lift = tread.matrix_world.to_quaternion() @ Vector((0, 0, 0.065))
    ankle = tread.matrix_world.translation + ankle_lift
    h, k, f = [point_world(arm, f"{bone}_{side}", use_rest=True) for bone in ("thigh", "shin", "foot")]
    max_reach = (h - k).length + (k - f).length
    return (hip - ankle).length, max_reach


def scan(assets, family):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30
    mount = _load_glb(assets / f"creatures/{family}_mount/lod0.glb")
    saddle = _load_glb(assets / f"equipment/{family}_saddle/lod0.glb")
    rider = _load_glb(assets / "characters/human_base/lod0.glb")
    attach(saddle, mount["sockets"]["socket_saddle"])
    attach(rider, mount["sockets"]["socket_rider"], _seat_offset(rider))
    arm = mount["armature"]
    result = {}
    for name, strip in sorted(mount["strips"].items()):
        _play(mount, name, 0)
        _play(rider, RIDING.get(name, "RideIdle"), 0)
        first, last = (round(v) for v in strip.action.frame_range)
        global_min, global_max = np.full(3, np.inf), np.full(3, -np.inf)
        mount_min, mount_max = np.full(3, np.inf), np.full(3, -np.inf)
        reach = [0.0, 0.0]
        saddle_seat_m = []
        for frame in range(first, last + 1):
            scene.frame_set(frame)
            graph = bpy.context.evaluated_depsgraph_get()
            l, h = bounds(mount, graph)
            mount_min, mount_max = np.minimum(mount_min, l), np.maximum(mount_max, h)
            for model in (saddle, rider):
                lo, hi = bounds(model, graph)
                l, h = np.minimum(l, lo), np.maximum(h, hi)
            global_min, global_max = np.minimum(global_min, l), np.maximum(global_max, h)
            for i, (side, socket) in enumerate((("l", "left"), ("r", "right"))):
                required, possible = leg_reach(rider, saddle, side, socket)
                reach[i] = max(reach[i], required - possible)
            saddle_seat_m.append(mount["sockets"]["socket_rider"].matrix_world.translation.z)
        def extents(low, high):
            return {
                "left_m": round(float(low[0]), 4), "right_m": round(float(high[0]), 4),
                "forward_m": round(float(-low[1]), 4), "back_m": round(float(high[1]), 4),
                "floor_m": round(float(low[2]), 4), "ceiling_m": round(float(high[2]), 4),
            }
        result[name] = {
            "frames": last - first + 1,
            "mount": extents(mount_min, mount_max),
            "with_rider_and_saddle": extents(global_min, global_max),
            "maximum_beyond_leg_reach_m": list(map(lambda x: round(x, 4), reach)),
            "rider_socket_height_range_m": [round(f(saddle_seat_m), 4) for f in (min, max)],
        }
    if arm is None or not result:
        raise ValueError(f"Expected a rig and clips for {family}")
    return result


def main():
    assets, output = map(Path, sys.argv[sys.argv.index("--") + 1:])
    reports = {family: scan(assets, family) for family in SCANNED_MOUNTS}
    output.write_text(json.dumps(reports, indent=2) + "\n")


if __name__ == "__main__":
    main()
